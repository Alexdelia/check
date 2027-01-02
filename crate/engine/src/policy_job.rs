use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{PlanState, PlannedCheck, ReadyCheck};
use rewrite::{PolicyRewrite, PolicyTask, judge_policy};
use setting::Kind;
use tree::ByteRule;
use verdict::Judgment;

use crate::attempt::{Attempt, AttemptEnd};
use crate::carried::Carried;
use crate::check_end::CheckEnd;
use crate::check_run::CheckRun;
use crate::company::Visit;
use crate::input_stamp::InputStamp;
use crate::moved_end::unsure_end;
use crate::movement::{Movement, Watch};
use crate::place_reader::{stored_reader, target_reader};
use crate::policy_check::PolicyCheck;
use crate::renewal::Renewal;
use crate::ruling::Ruling;
use crate::stored::{Keeping, unjudged_count};
use crate::workplace::{PlaceKind, Workplace};
use crate::writer::Writer;

pub(crate) struct PolicyJob<'run> {
	pub planned_list: &'run [Arc<PlannedCheck>],
	pub run: &'run CheckRun<'run>,
}

impl PolicyJob<'_> {
	fn again<'call>(
		&'call self,
		check: &'call PolicyCheck<'call>,
		judgment: Judgment,
		movement: &'call Movement,
		attempt: Attempt,
	) -> LocalFuture<'call, AttemptEnd> {
		Box::pin(async move {
			let subject_set = movement.doubtful_unit_set();
			let settled = judgment.without(&subject_set);
			let next = attempt.settled_by(check.ready, &settled);
			self.keep(check, settled, false).await;
			Renewal {
				attempt: next,
				original: check.original,
				run: self.run,
			}
			.end()
			.await
		})
	}

	fn attempt_map<'call>(
		&'call self,
		open_map: &'call BTreeMap<String, Carried>,
	) -> LocalFuture<'call, io::Result<BTreeMap<String, AttemptEnd>>> {
		Box::pin(async move {
			let is_alone = open_map.values().any(|carried| carried.attempt.is_alone);
			let company = self.run.company(PlaceKind::Worktree);
			let visit = company.visit(is_alone, false).await;
			let end_map = self.attempted(open_map, &visit).await;
			drop(visit);
			end_map
		})
	}

	fn attempted<'call>(
		&'call self,
		open_map: &'call BTreeMap<String, Carried>,
		visit: &'call Visit<'call>,
	) -> LocalFuture<'call, io::Result<BTreeMap<String, AttemptEnd>>> {
		Box::pin(async move {
			let check_list = self.check_list(open_map).await?;
			let rewrite_list = self.judged(&check_list).await?;
			let mut end_map = BTreeMap::new();
			for (check, rewrite) in check_list.iter().zip(rewrite_list) {
				let end = self.ended(check, rewrite, visit.was_alone()).await;
				drop(end_map.insert(check.planned.check.name.clone(), end));
			}
			Ok(end_map)
		})
	}

	fn check_list<'call>(
		&'call self,
		open_map: &'call BTreeMap<String, Carried>,
	) -> LocalFuture<'call, io::Result<Vec<PolicyCheck<'call>>>> {
		Box::pin(async move {
			let mut check_list = Vec::new();
			for carried in open_map.values() {
				let (Kind::Policy(policy), PlanState::Ready(ready)) =
					(&carried.planned.check.kind, &carried.planned.state)
				else {
					continue;
				};
				let root = self.run.opened.workspace.root.clone();
				let input_set = ready.input_set.clone();
				check_list.push(PolicyCheck {
					attempt: &carried.attempt,
					original: &carried.original,
					planned: &carried.planned,
					ready,
					stamp: on_thread(move || Arc::new(InputStamp::of(&root, &input_set))).await?,
					task: PolicyTask {
						path_list: path_list(ready),
						policy: policy.clone(),
						state_map: ready.state_map.clone(),
					},
				});
			}
			Ok(check_list)
		})
	}

	pub(crate) fn end_list(&self) -> LocalFuture<'_, Vec<(String, CheckEnd)>> {
		Box::pin(async move {
			let mut end_list = Vec::new();
			let mut open_map: BTreeMap<String, Carried> = self
				.planned_list
				.iter()
				.filter_map(|planned| match &planned.state {
					PlanState::Ready(ready) => Some((
						planned.check.name.clone(),
						Carried::new(planned, ready, self.run.opened.listed),
					)),
					PlanState::Blocked(_) | PlanState::Skipped(_) => None,
				})
				.collect();
			while !open_map.is_empty() {
				let mut attempted = self.attempt_map(&open_map).await;
				let mut next_map = BTreeMap::new();
				for (name, carried) in open_map {
					let end = match &mut attempted {
						Ok(end_map) => end_map
							.remove(&name)
							.unwrap_or_else(|| AttemptEnd::ended(CheckEnd::judged(&[]))),
						Err(error) => AttemptEnd::ended(CheckEnd::broken(format!(
							"cannot read the files: {error}"
						))),
					};
					match end {
						AttemptEnd::Again(again) => {
							drop(next_map.insert(name, carried.after(*again)));
						}
						AttemptEnd::Ended(ended) => end_list.push((name, carried.whole(*ended))),
					}
				}
				open_map = next_map;
			}
			end_list
		})
	}

	fn ended<'call>(
		&'call self,
		check: &'call PolicyCheck<'call>,
		policy: PolicyRewrite,
		was_alone: bool,
	) -> LocalFuture<'call, AttemptEnd> {
		Box::pin(async move {
			let judgment = policy.rewrite.judgment;
			let end = CheckEnd {
				duration: policy.duration,
				..policy_end(check.ready, &judgment)
			};
			let workspace = &self.run.opened.workspace;
			if !workspace.is_worktree() {
				self.keep(check, judgment, true).await;
				return AttemptEnd::ended(end);
			}
			let ended = self.run.session.clock().now();
			let watch = Watch {
				before: &check.stamp,
				folder: &Arc::default(),
				known_folder_set: &BTreeSet::new(),
				place: &Workplace::worktree(workspace, check.attempt),
				planned: check.planned,
				run: self.run,
				started: None,
				was_alone,
			};
			let movement = match watch.movement().await {
				Ok(movement) => movement,
				Err(error) => return AttemptEnd::ended(unsure_end(end, &error)),
			};
			match check.ruling(&movement, &end) {
				Ruling::AgainInDoubt
				| Ruling::AgainInSnapshot
				| Ruling::AgainUnwatched
				| Ruling::AgainWatched
				| Ruling::AgainWhole
				| Ruling::Proof(_) => {
					let next = Attempt {
						listed: ended,
						listing: Some(Arc::clone(&movement.listing)),
						..check
							.attempt
							.after(PlaceKind::Worktree, &movement, &Writer::default())
					};
					self.again(check, judgment, &movement, next).await
				}
				Ruling::Blamed(_) | Ruling::Counted => {
					self.keep(check, judgment, true).await;
					AttemptEnd::ended(end)
				}
				Ruling::Restless(path_set) => AttemptEnd::ended(check.restless(end, &path_set)),
				Ruling::Unstored(path_set) => AttemptEnd::ended(check.unproven(end, &path_set)),
			}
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
					.filter(|task| !task.policy.by_name())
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

	fn keep<'call>(
		&'call self,
		check: &'call PolicyCheck<'call>,
		judgment: Judgment,
		is_whole: bool,
	) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let keeping = Keeping {
				has_failed: check.attempt.has_failed,
				judgment,
				now: self.run.session.clock().now(),
				planned: Arc::clone(check.planned),
				store: self.run.opened.store.clone(),
			};
			let written = on_thread(move || {
				if is_whole {
					keeping.keep_whole()
				} else {
					keeping.keep_part()
				}
			})
			.await
			.flatten();
			if let Err(error) = written {
				self.run.warn_cache(&error);
			}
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
	CheckEnd {
		note: judgment.note.clone(),
		..CheckEnd::judged(&judgment.failure_list())
	}
}
