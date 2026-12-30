use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{PlanState, PlannedCheck, ReadyCheck};
use rewrite::{PolicyRewrite, PolicyTask, judge_policy};
use setting::Kind;
use tree::ByteRule;
use verdict::{Failure, Judgment};

use crate::check_end::{CheckEnd, Warning};
use crate::check_job::with_stored_failure;
use crate::check_run::CheckRun;
use crate::input_stamp::InputStamp;
use crate::moved_input::{moved_message, moved_on_disk, stamped};
use crate::place_reader::{stored_reader, target_reader};
use crate::stored::{Keeping, unjudged_count};

pub(crate) struct PolicyJob<'run> {
	pub planned_list: &'run [Arc<PlannedCheck>],
	pub run: &'run CheckRun<'run>,
}

struct PolicyCheck<'run> {
	planned: &'run Arc<PlannedCheck>,
	ready: &'run ReadyCheck,
	stamp: InputStamp,
	task: PolicyTask,
}

impl PolicyJob<'_> {
	fn broken_list(&self, error: &io::Error) -> Vec<(String, CheckEnd)> {
		self.planned_list
			.iter()
			.map(|planned| {
				let message = format!("cannot read the files: {error}");
				(planned.check.name.clone(), CheckEnd::broken(message))
			})
			.collect()
	}

	fn check_list(&self) -> LocalFuture<'_, io::Result<Vec<PolicyCheck<'_>>>> {
		Box::pin(async move {
			let mut check_list = Vec::new();
			for planned in self.planned_list {
				let (Kind::Policy(policy), PlanState::Ready(ready)) =
					(&planned.check.kind, &planned.state)
				else {
					continue;
				};
				check_list.push(PolicyCheck {
					planned,
					ready,
					stamp: stamped(ready, &self.run.opened.workspace.root).await?,
					task: PolicyTask {
						path_list: path_list(ready),
						policy: policy.clone(),
					},
				});
			}
			Ok(check_list)
		})
	}

	pub(crate) fn end_list(&self) -> LocalFuture<'_, Vec<(String, CheckEnd)>> {
		Box::pin(async move {
			let check_list = match self.check_list().await {
				Ok(check_list) => check_list,
				Err(error) => return self.broken_list(&error),
			};
			let rewrite_list = match self.judged(&check_list).await {
				Ok(rewrite_list) => rewrite_list,
				Err(error) => return self.broken_list(&error),
			};
			let mut end_list = Vec::new();
			for (check, rewrite) in check_list.iter().zip(rewrite_list) {
				let end = self.kept(check, rewrite).await;
				end_list.push((check.planned.check.name.clone(), end));
			}
			end_list
		})
	}

	fn judged<'call>(
		&'call self,
		check_list: &'call [PolicyCheck<'call>],
	) -> LocalFuture<'call, io::Result<Vec<PolicyRewrite>>> {
		Box::pin(async move {
			let task_list: Vec<PolicyTask> =
				check_list.iter().map(|check| check.task.clone()).collect();
			let encoded_set = encoded_set(check_list);
			let workspace = Arc::clone(&self.run.opened.workspace);
			let thread_count = self.run.permit_count;
			let clock = self.run.session.clock().detached();
			on_thread(move || {
				let path_list: Vec<PathBuf> = task_list
					.iter()
					.flat_map(|task| task.path_list.iter().cloned())
					.collect();
				let reader = stored_reader(
					&workspace,
					&encoded_set,
					target_reader(&workspace, &path_list)?,
				)?;
				Ok(judge_policy(&task_list, &reader, thread_count, &*clock))
			})
			.await?
		})
	}

	fn kept<'call>(
		&'call self,
		check: &'call PolicyCheck<'call>,
		policy: PolicyRewrite,
	) -> LocalFuture<'call, CheckEnd> {
		Box::pin(async move {
			let judgment = policy.rewrite.judgment;
			let mut end = CheckEnd {
				duration: policy.duration,
				..policy_end(check.ready, &judgment)
			};
			if let Some(message) = self.moved(check).await {
				end.warning_list.push(Warning::new(message));
				return with_stored_failure(check.ready, end);
			}
			let keeping = Keeping {
				judgment,
				now: self.run.session.clock().now(),
				planned: Arc::clone(check.planned),
				store: self.run.opened.store.clone(),
			};
			let written = on_thread(move || keeping.keep()).await.flatten();
			if let Err(error) = written {
				self.run.warn_cache(&error);
			}
			with_stored_failure(check.ready, end)
		})
	}

	fn moved<'call>(
		&'call self,
		check: &'call PolicyCheck<'call>,
	) -> LocalFuture<'call, Option<String>> {
		Box::pin(async move {
			if !self.run.opened.workspace.is_worktree() {
				return None;
			}
			let found = moved_on_disk(self.run, check.planned, check.ready, &check.stamp).await;
			moved_message(found)
		})
	}
}

fn encoded_set(check_list: &[PolicyCheck<'_>]) -> BTreeSet<PathBuf> {
	check_list
		.iter()
		.flat_map(|check| &check.ready.held_map)
		.filter(|(_, rule)| **rule == ByteRule::Encoded)
		.map(|(path, _)| path.clone())
		.collect()
}

fn path_list(ready: &ReadyCheck) -> Vec<PathBuf> {
	ready
		.run_list
		.iter()
		.filter_map(|unit| unit.subject.path().map(PathBuf::from))
		.collect()
}

fn policy_end(ready: &ReadyCheck, judgment: &Judgment) -> CheckEnd {
	let unjudged = unjudged_count(ready, judgment);
	if unjudged > 0 {
		return CheckEnd::broken(format!("{unjudged} of its files were not judged"));
	}
	let failure_list: Vec<Failure> = judgment
		.failed_list
		.iter()
		.map(|failed| failed.failure.clone())
		.collect();
	CheckEnd {
		note: judgment.note.clone(),
		..CheckEnd::judged(&failure_list)
	}
}
