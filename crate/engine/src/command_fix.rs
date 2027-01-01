use std::io;
use std::sync::Arc;

use capture::LocalFuture;
use judge::{CommandRequest, repair_command};
use pipeline::StopSignal;
use plan::{PlannedCheck, ReadyCheck};
use setting::Kind;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::admission::{Admission, lane_list, slot};
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::execution::{Execution, prepared};
use crate::flight_turn::duration_text;
use crate::judged::{cargo_prepared, cargo_settled};
use crate::progress::ProgressView;
use crate::repair_refusal::writable_subject_list;
use crate::step_lane::StepLane;
use crate::stopwatch::Stopwatch;
use crate::workplace::Workplace;

pub(crate) struct CommandFix<'run> {
	pub planned: &'run Arc<PlannedCheck>,
	pub ready: &'run ReadyCheck,
	pub run: &'run CheckRun<'run>,
	pub stop: &'run StopSignal,
}

impl CommandFix<'_> {
	fn admission<'call>(&'call self, job: &'call CheckJob<'call>) -> LocalFuture<'call, Admission> {
		Box::pin(async move {
			let place = Workplace::worktree(&self.run.opened.workspace.root);
			let lane_list = lane_list(job, &place).await;
			let slot = slot(job).await;
			Admission {
				lane_list,
				lead: None,
				place,
				slot,
			}
		})
	}

	pub(crate) fn performed(&self) -> LocalFuture<'_, Option<String>> {
		Box::pin(async move {
			let name = &self.planned.check.name;
			let workspace = &self.run.opened.workspace;
			let subject_list =
				match writable_subject_list(workspace, self.planned, self.ready).await {
					Ok(subject_list) if subject_list.is_empty() => return None,
					Ok(subject_list) => subject_list,
					Err(error) => return Some(format!("{name} repaired nothing: {error}")),
				};
			let job = CheckJob {
				planned: self.planned,
				ready: self.ready,
				row: None,
				run: self.run,
				stop: self.stop,
			};
			let admission = tokio::select! {
				biased;
				() = self.run.session.cancelled() => return None,
				admission = self.admission(&job) => admission,
			};
			let repaired = self.repaired(&job, &admission, &subject_list).await;
			admission.release();
			match repaired {
				Ok(judgment) => match judgment.end {
					JudgeEnd::Broken(breakage) => Some(format!(
						"{name} repaired nothing: {message}",
						message = breakage.message
					)),
					JudgeEnd::Judged | JudgeEnd::Stopped => None,
					JudgeEnd::TimedOut => Some(format!(
						"the repair of {name} timed out after {limit}",
						limit = duration_text(job.timeout())
					)),
				},
				Err(error) => Some(format!("{name} repaired nothing: {error}")),
			}
		})
	}

	fn repaired<'call>(
		&'call self,
		job: &'call CheckJob<'call>,
		admission: &'call Admission,
		subject_list: &'call [Subject],
	) -> LocalFuture<'call, io::Result<Judgment>> {
		Box::pin(async move {
			let Kind::Command(command) = &self.planned.check.kind else {
				return Err(io::Error::other("it has no command"));
			};
			let prepared = prepared(job, admission).await?;
			let clock = self.run.session.clock();
			let stopwatch = Stopwatch::new(clock, job.timeout());
			let step = StepLane {
				slot: admission.slot.as_ref(),
				..StepLane::new(&self.planned.check.name, self.run, self.stop, &stopwatch)
			};
			let progress = ProgressView::new(clock, None);
			let execution = Execution {
				admission,
				prepared: &prepared,
				progress: &progress,
				step: &step,
			};
			cargo_prepared(job, &execution).await?;
			let judgment = repair_command(&CommandRequest {
				check: &self.planned.check,
				command,
				env_list: &prepared.env_list,
				permit: &self.run.permit,
				permit_count: self.run.permit_count,
				progress: &|told| execution.progress.tell(told),
				root: &admission.place.root,
				scratch: &prepared.folder.scratch,
				step: &step,
				subject_list,
			})
			.await;
			cargo_settled(job, &execution, &[])?;
			Ok(judgment)
		})
	}
}
