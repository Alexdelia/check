use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use capture::LocalFuture;
use finding::ProjectFile;
use once::FlightLead;
use pipeline::StopSignal;
use plan::{PlannedCheck, ReadyCheck};
use proc::ReportRowHandle;
use setting::{Kind, UnitRule};
use verdict::Subject;

use crate::admission::{Admission, lane_list, slot, visit};
use crate::attempt::{Attempt, AttemptEnd};
use crate::cargo_folder::cargo_folder;
use crate::check_end::{CheckEnd, Warning};
use crate::check_run::CheckRun;
use crate::execution::executed;
use crate::flight_turn::{FlightTurn, flight_turn};
use crate::free_place::refilled;
use crate::judged_listing::JudgedListing;
use crate::unwatched_place::{UnwatchedPlace, unwatched_place};
use crate::workplace::Workplace;

pub(crate) const JOB_VARIABLE: &str = "CARGO_BUILD_JOBS";
const TIMEOUT: Duration = Duration::from_mins(9);

#[derive(Clone, Copy)]
pub(crate) struct CheckJob<'run> {
	pub attempt: &'run Attempt,
	pub original: &'run Arc<PlannedCheck>,
	pub planned: &'run Arc<PlannedCheck>,
	pub ready: &'run ReadyCheck,
	pub row: Option<&'run ReportRowHandle<'run>>,
	pub run: &'run CheckRun<'run>,
	pub stop: &'run StopSignal,
}

enum Admitted<'run> {
	Answered(Box<CheckEnd>),
	Running(Box<Admission<'run>>),
}

impl CheckJob<'_> {
	fn admission(
		&self,
		lead: Option<FlightLead>,
		place: Workplace,
	) -> LocalFuture<'_, io::Result<Admission<'_>>> {
		Box::pin(async move {
			let lane_list = lane_list(self, &place).await;
			let slot = slot(self).await;
			let visit = visit(self, place.kind).await;
			if self.attempt.is_alone
				&& let Some(snapshot) = self.run.place.known_snapshot(place.kind)
			{
				refilled(self, snapshot).await?;
			}
			Ok(Admission {
				lane_list,
				lead,
				place,
				slot,
				visit,
			})
		})
	}

	fn admitted(&self) -> LocalFuture<'_, io::Result<Admitted<'_>>> {
		Box::pin(async move {
			loop {
				let lead = match flight_turn(self).await {
					FlightTurn::Answered(end) => return Ok(Admitted::Answered(end)),
					FlightTurn::Led(lead) => lead,
				};
				let unwatched = unwatched_place(self).await?;
				match unwatched {
					UnwatchedPlace::Any => {}
					UnwatchedPlace::Refused(end) => return Ok(Admitted::Answered(end)),
					UnwatchedPlace::Worktree(place) => {
						let admission = self.admission(lead, *place).await?;
						return Ok(Admitted::Running(Box::new(admission)));
					}
				}
				let free = self.run.place.free(self).await?;
				if let Some(place) = free {
					let admission = self.admission(lead, place).await?;
					return Ok(Admitted::Running(Box::new(admission)));
				}
				drop(lead);
				self.run.place.wait_for_snapshot(self).await?;
			}
		})
	}

	pub(crate) fn attempted(&self) -> LocalFuture<'_, AttemptEnd> {
		Box::pin(async move {
			let admitted = tokio::select! {
				biased;
				() = self.run.session.cancelled() => {
					return AttemptEnd::ended(self.stopped_end());
				}
				() = self.stop.stopped() => return AttemptEnd::ended(self.stopped_end()),
				admitted = self.admitted() => admitted,
			};
			match admitted {
				Err(error) => AttemptEnd::ended(CheckEnd::broken(format!(
					"cannot prepare a snapshot of the target: {error}"
				))),
				Ok(Admitted::Answered(end)) => AttemptEnd::Ended(end),
				Ok(Admitted::Running(admission)) => {
					if self.run.is_failed_fast.get() {
						admission.release();
						return AttemptEnd::ended(self.stopped_end());
					}
					let end = executed(self, &admission).await;
					admission.release();
					end
				}
			}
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

	pub(crate) fn is_file_unit(&self) -> bool {
		self.planned.check.unit == UnitRule::File
	}

	pub(crate) fn is_stopped(&self) -> bool {
		self.stop.is_stopped()
			|| self.run.is_failed_fast.get()
			|| self.run.session.proceed().is_err()
	}

	pub(crate) fn is_writer(&self) -> bool {
		matches!(self.planned.check.kind, Kind::Command(_) | Kind::Test(_))
	}

	pub(crate) fn listing(&self) -> JudgedListing {
		JudgedListing::of(&self.run.opened.workspace, self.attempt)
	}

	pub(crate) fn project_file(&self) -> ProjectFile {
		self.run.project_file.of(self.listing())
	}

	pub(crate) fn stopped_end(&self) -> CheckEnd {
		CheckEnd::not_run(if self.run.session.proceed().is_err() {
			"stopped"
		} else {
			"fail-fast"
		})
	}

	pub(crate) fn subject_set(&self) -> BTreeSet<Subject> {
		self.ready
			.run_list
			.iter()
			.map(|unit| unit.subject.clone())
			.collect()
	}

	pub(crate) fn target_dir(&self, admission: &Admission<'_>) -> Option<PathBuf> {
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
}
