use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use capture::LocalFuture;
use pipeline::{
	Estimate, FailPolicy, Graph, Job, StopSignal, TaskId, TaskSpec, WorkEnd, run_graph,
};
use plan::{PlanState, PlannedCheck, ReadyCheck};
use proc::ReportRowHandle;
use setting::Kind;
use workspace::Target;

use crate::attempt_series::AttemptSeries;
use crate::check_end::CheckEnd;
use crate::check_log::written;
use crate::check_run::CheckRun;
use crate::message_turn::one_by_one;
use crate::open_file::OpenFileBudget;
use crate::policy_job::PolicyJob;
use crate::row_end::RowTeller;
use crate::settled::settled_end;

pub(crate) struct CheckGraph<'run> {
	end_map: RefCell<BTreeMap<String, Rc<CheckEnd>>>,
	row_map: RefCell<BTreeMap<String, Rc<ReportRowHandle<'run>>>>,
	run: &'run CheckRun<'run>,
	task_map: BTreeMap<TaskId, Vec<Arc<PlannedCheck>>>,
	teller: &'run RowTeller<'run>,
}

impl<'run> CheckGraph<'run> {
	fn blocked_by(&self, planned: &PlannedCheck) -> Option<String> {
		let end_map = self.end_map.borrow();
		planned
			.check
			.after_list
			.iter()
			.find(|need| {
				end_map
					.get(*need)
					.is_some_and(|end| end.is_failure() || end.is_not_run())
			})
			.cloned()
	}

	fn checked<'call>(
		&'call self,
		planned: &'call Arc<PlannedCheck>,
		ready: &'call ReadyCheck,
		stop: &'call StopSignal,
	) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let name = &planned.check.name;
			let found = self.row_map.borrow().get(name).cloned();
			let Some(row) = found else {
				return;
			};
			let series = AttemptSeries {
				planned,
				ready,
				row: Some(&row),
				run: self.run,
				stop,
			};
			let end = series.end().await;
			drop(row);
			self.settle(planned, end);
		})
	}

	pub(crate) fn end_map(mut self) -> LocalFuture<'run, BTreeMap<String, Rc<CheckEnd>>> {
		Box::pin(async move {
			self.start_rows();
			self.task_map = self.node_list();
			let fails_fast = self.run.option.fail_fast;
			if !self.run.is_failed_fast.get()
				&& let Ok(graph) = Graph::new(self.spec_list())
			{
				let policy = if fails_fast {
					FailPolicy::Fast {
						finish_within: Duration::ZERO,
					}
				} else {
					FailPolicy::KeepGoing
				};
				let clock = self.run.session.clock();
				let budget = OpenFileBudget::new(self.run.check_count);
				drop(run_graph(&graph, &self, &budget, clock, policy).await);
			}
			self.settle_rest();
			self.end_map.take()
		})
	}

	fn is_policy(&self, id: &TaskId) -> bool {
		self.task_map
			.get(id)
			.into_iter()
			.flatten()
			.any(|planned| matches!(planned.check.kind, Kind::Policy(_)))
	}

	pub(crate) fn new(run: &'run CheckRun<'run>, teller: &'run RowTeller<'run>) -> Self {
		Self {
			end_map: RefCell::default(),
			row_map: RefCell::default(),
			run,
			task_map: BTreeMap::new(),
			teller,
		}
	}

	fn node_list(&self) -> BTreeMap<TaskId, Vec<Arc<PlannedCheck>>> {
		let end_map = self.end_map.borrow();
		let mut policy_map: BTreeMap<BTreeSet<String>, Vec<Arc<PlannedCheck>>> = BTreeMap::new();
		let mut task_map = BTreeMap::new();
		for planned in &self.run.opened.check_list {
			let check = &planned.check;
			if end_map.contains_key(&check.name) {
				continue;
			}
			if matches!(check.kind, Kind::Policy(_)) {
				let need_set = check.after_list.iter().cloned().collect();
				policy_map
					.entry(need_set)
					.or_default()
					.push(Arc::clone(planned));
			} else {
				drop(task_map.insert(TaskId::new(check.name.clone()), vec![Arc::clone(planned)]));
			}
		}
		task_map.extend(
			policy_map
				.into_values()
				.enumerate()
				.map(|(number, group)| (TaskId::new(format!("policy:{number}")), group)),
		);
		task_map
	}

	fn policy_judged<'call>(&'call self, id: &'call TaskId) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let group = self.unblocked(id);
			let row_list: Vec<_> = {
				let row_map = self.row_map.borrow();
				group
					.iter()
					.filter_map(|planned| row_map.get(&planned.check.name).cloned())
					.collect()
			};
			for row in &row_list {
				row.started();
			}
			drop(row_list);
			let job = PolicyJob {
				planned_list: &group,
				run: self.run,
			};
			let mut end_map: BTreeMap<String, CheckEnd> =
				job.end_list().await.into_iter().collect();
			for planned in &group {
				if let Some(end) = end_map.remove(&planned.check.name) {
					self.settle(planned, end);
				}
			}
		})
	}

	fn settle(&self, planned: &PlannedCheck, end: CheckEnd) {
		let name = &planned.check.name;
		if self.run.option.fail_fast && end.is_failure() {
			self.run.is_failed_fast.set(true);
		}
		let logged = written(self.run, name, end);
		let row = self
			.row_map
			.borrow_mut()
			.remove(name)
			.and_then(Rc::into_inner);
		if let Some(ended_row) = row {
			self.teller.tell(ended_row, planned, &logged);
		}
		drop(
			self.end_map
				.borrow_mut()
				.insert(name.clone(), Rc::new(logged)),
		);
	}

	fn settle_rest(&self) {
		let reason = if self.run.session.proceed().is_err() {
			"stopped"
		} else {
			"fail-fast"
		};
		for planned in &self.run.opened.check_list {
			let is_known = self.end_map.borrow().contains_key(&planned.check.name);
			if !is_known {
				self.settle(planned, CheckEnd::not_run(reason));
			}
		}
	}

	fn spec_list(&self) -> Vec<TaskSpec> {
		let task_of = |need: &String| {
			self.task_map
				.iter()
				.find(|(_, group)| group.iter().any(|planned| planned.check.name == *need))
				.map(|(id, _)| id.clone())
		};
		let spec_list = self
			.task_map
			.iter()
			.map(|(id, group)| TaskSpec {
				id: id.clone(),
				need_list: group
					.first()
					.into_iter()
					.flat_map(|planned| planned.check.after_list.iter().filter_map(task_of))
					.collect::<BTreeSet<_>>()
					.into_iter()
					.collect(),
				weight: 0,
			})
			.collect();
		match self.run.opened.workspace.target {
			Target::Message(_) => one_by_one(spec_list, |id| self.is_policy(id)),
			Target::Commit(_) | Target::Index(_) | Target::Worktree => spec_list,
		}
	}

	fn start_rows(&self) {
		for planned in &self.run.opened.check_list {
			let name = &planned.check.name;
			let label = self.run.ref_name.label(name);
			if let Ok(row) = self.run.session.report_row(label) {
				drop(self.row_map.borrow_mut().insert(name.clone(), Rc::new(row)));
			}
		}
		for planned in &self.run.opened.check_list {
			if let Some(end) = settled_end(self.run, planned) {
				self.settle(planned, end);
			}
		}
	}

	fn unblocked(&self, id: &TaskId) -> Vec<Arc<PlannedCheck>> {
		let mut open_list = Vec::new();
		for planned in self.task_map.get(id).into_iter().flatten() {
			match self.blocked_by(planned) {
				Some(need) => self.settle(planned, CheckEnd::not_run(&format!("after {need}"))),
				None => open_list.push(Arc::clone(planned)),
			}
		}
		open_list
	}
}

impl Job for CheckGraph<'_> {
	fn estimate(&self, _id: &TaskId, _elapsed: Duration) -> Estimate {
		Estimate::Unknown
	}

	fn is_followed(&self, _id: &TaskId) -> bool {
		false
	}

	fn run(&self, id: &TaskId, stop: StopSignal, _held: u32) -> LocalFuture<'_, WorkEnd> {
		let task = id.clone();
		Box::pin(async move {
			if self.run.is_failed_fast.get() || self.run.session.proceed().is_err() {
				return WorkEnd::Stopped;
			}
			if self.is_policy(&task) {
				self.policy_judged(&task).await;
			} else {
				for planned in self.unblocked(&task) {
					if let PlanState::Ready(ready) = &planned.state {
						self.checked(&planned, ready, &stop).await;
					}
				}
			}
			if self.run.is_failed_fast.get() {
				WorkEnd::Failed
			} else {
				WorkEnd::Passed
			}
		})
	}
}
