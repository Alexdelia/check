use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use capture::LocalFuture;
use once::FlightLead;
use pipeline::StopSignal;
use plan::{PlannedCheck, ReadyCheck};
use proc::ReportRowHandle;
use setting::UnitRule;

use crate::admission::{Admission, lane_list, slot};
use crate::cargo_folder::cargo_folder;
use crate::check_end::{CheckEnd, Verdict, Warning, joined};
use crate::check_run::CheckRun;
use crate::execution::executed;
use crate::flight_turn::{FlightTurn, flight_turn};

pub(crate) const JOB_VARIABLE: &str = "CARGO_BUILD_JOBS";
const TIMEOUT: Duration = Duration::from_mins(9);

#[derive(Clone, Copy)]
pub(crate) struct CheckJob<'run> {
	pub planned: &'run Arc<PlannedCheck>,
	pub ready: &'run ReadyCheck,
	pub row: Option<&'run ReportRowHandle<'run>>,
	pub run: &'run CheckRun<'run>,
	pub stop: &'run StopSignal,
}

enum Admitted {
	Answered(Box<CheckEnd>),
	Running(Box<Admission>),
}

impl CheckJob<'_> {
	fn admitted(&self) -> LocalFuture<'_, Admitted> {
		Box::pin(async move {
			let lead: Option<FlightLead> = match flight_turn(self).await {
				FlightTurn::Answered(end) => return Admitted::Answered(end),
				FlightTurn::Led(lead) => lead,
			};
			let place = match self.run.place.of(self.run.opened, self.planned).await {
				Ok(place) => place,
				Err(error) => {
					return Admitted::Answered(Box::new(CheckEnd::broken(format!(
						"cannot prepare a snapshot of the target: {error}"
					))));
				}
			};
			let lane_list = lane_list(self, &place).await;
			let slot = slot(self).await;
			Admitted::Running(Box::new(Admission {
				lane_list,
				lead,
				place,
				slot,
			}))
		})
	}

	pub(crate) fn cargo_variable_list(
		&self,
		held: u32,
		target: Option<&PathBuf>,
	) -> Vec<(OsString, OsString)> {
		let job_count =
			(!self.is_file_unit()).then(|| (JOB_VARIABLE.into(), held.max(1).to_string().into()));
		let target_dir =
			target.map(|folder| ("CARGO_TARGET_DIR".into(), folder.clone().into_os_string()));
		job_count.into_iter().chain(target_dir).collect()
	}

	pub(crate) fn end(&self) -> LocalFuture<'_, CheckEnd> {
		Box::pin(async move {
			let admitted = tokio::select! {
				biased;
				() = self.run.session.cancelled() => return self.stopped_end(),
				() = self.stop.stopped() => return self.stopped_end(),
				admitted = self.admitted() => admitted,
			};
			match admitted {
				Admitted::Answered(end) => *end,
				Admitted::Running(admission) => {
					if self.run.is_failed_fast.get() {
						admission.release();
						return self.stopped_end();
					}
					let end = executed(self, &admission).await;
					admission.release();
					end
				}
			}
		})
	}

	pub(crate) fn is_file_unit(&self) -> bool {
		self.planned.check.unit == UnitRule::File
	}

	pub(crate) fn is_stopped(&self) -> bool {
		self.stop.is_stopped()
			|| self.run.is_failed_fast.get()
			|| self.run.session.proceed().is_err()
	}

	pub(crate) fn stopped_end(&self) -> CheckEnd {
		CheckEnd::not_run(if self.run.session.proceed().is_err() {
			"stopped"
		} else {
			"fail-fast"
		})
	}

	pub(crate) fn target_dir(&self, admission: &Admission) -> Option<PathBuf> {
		cargo_folder(&self.planned.check).map(|name| admission.place.target.join(name))
	}

	pub(crate) fn timeout(&self) -> Duration {
		self.run
			.option
			.timeout
			.or(self.planned.check.timeout)
			.unwrap_or(TIMEOUT)
	}

	pub(crate) fn waits(&self, holder: &str) {
		self.run.warn_once(&Warning::new(format!(
			"{name}: waiting for {holder}",
			name = self.planned.check.name
		)));
	}

	pub(crate) fn with_stored_failure(&self, end: CheckEnd) -> CheckEnd {
		with_stored_failure(self.ready, end)
	}
}

pub(crate) fn with_stored_failure(ready: &ReadyCheck, end: CheckEnd) -> CheckEnd {
	if ready.failed_list.is_empty() || matches!(end.verdict, Verdict::NotRun(_)) {
		return end;
	}
	let stored_list = ready.failed_list.iter().map(|stored| &stored.failure);
	CheckEnd {
		finding_list: stored_list
			.clone()
			.flat_map(|failure| failure.finding_list.iter().cloned())
			.chain(end.finding_list)
			.collect(),
		shows_stored: true,
		text: joined(
			stored_list
				.map(|failure| failure.text.as_str())
				.chain([end.text.as_str()]),
		),
		verdict: match end.verdict {
			Verdict::Passed => Verdict::Failed,
			verdict @ (Verdict::Broken(_)
			| Verdict::Failed
			| Verdict::NotRun(_)
			| Verdict::Skipped(_)) => verdict,
		},
		..end
	}
}
