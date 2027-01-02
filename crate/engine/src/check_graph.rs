use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use capture::LocalFuture;
use futures::future::join_all;
use pipeline::{Estimate, FailPolicy, Graph, Job, StopSignal, TaskId, WorkEnd, run_graph};
use plan::{PlanState, PlannedCheck};
use setting::Kind;

use crate::attempt::ATTEMPT_LIMIT;
use crate::attempt_series::AttemptSeries;
use crate::carried::Carried;
use crate::check_book::{CheckBook, EndMap};
use crate::check_end::CheckEnd;
use crate::check_run::CheckRun;
use crate::check_task::{TaskMap, spec_list, task_map};
use crate::kept_check::{KeptTurn, ListingOfNow, can_be_asked_again, is_open};
use crate::open_file::OpenFileBudget;
use crate::policy_job::PolicyJob;
use crate::settled::settled_end;

pub(crate) struct CheckGraph<'run> {
	book: CheckBook<'run>,
	kept_list: RefCell<Vec<Arc<PlannedCheck>>>,
	run: &'run CheckRun<'run>,
	task_map: TaskMap,
}

impl<'run> CheckGraph<'run> {
	fn carried(&self, planned: &Arc<PlannedCheck>) -> Option<Carried> {
		match &planned.state {
			PlanState::Ready(ready) => Some(Carried::new(planned, ready, self.run.opened.listed)),
			PlanState::Blocked(_) | PlanState::Skipped(_) => None,
		}
	}

	fn checked(&self, carried: Carried) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			let planned = Arc::clone(&carried.planned);
			let name = planned.check.name.clone();
			if matches!(planned.check.kind, Kind::Policy(_)) {
				return self.policy_judged(vec![(planned, carried)]).await;
			}
			let row = self.book.row(&name);
			let series = AttemptSeries {
				row: row.as_deref(),
				run: self.run,
			};
			let end = series.end(carried).await;
			drop(row);
			self.book.settle(&planned, end);
		})
	}

	pub(crate) fn end_map(mut self) -> LocalFuture<'run, EndMap> {
		Box::pin(async move {
			self.book.open();
			self.settle_known();
			self.task_map = task_map(
				&self.run.opened.check_list,
				&self.book.end_map(),
				&mut self.kept_list.borrow_mut(),
			);
			if !self.run.cut.is_due()
				&& let Ok(graph) = Graph::new(spec_list(&self.task_map))
			{
				let clock = self.run.session.clock();
				let budget = OpenFileBudget::new(self.run.check_count);
				drop(run_graph(&graph, &self, &budget, clock, FailPolicy::KeepGoing).await);
			}
			self.kept_again().await;
			self.book.settle_rest();
			self.book.end_map()
		})
	}

	fn kept_again(&self) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			for _ in 0..ATTEMPT_LIMIT {
				let kept_list = self.kept_list.borrow().clone();
				let has_run = !self.run.started_set.borrow().is_empty();
				if kept_list.is_empty() || !has_run || self.run.cut.is_due() {
					return;
				}
				let Ok(now) = ListingOfNow::of(self.run).await else {
					return;
				};
				let turn_list =
					join_all(kept_list.iter().map(|planned| now.turn(self.run, planned))).await;
				let mut still_list = Vec::new();
				let mut open_list = Vec::new();
				for (planned, turn) in kept_list.into_iter().zip(turn_list) {
					match turn {
						KeptTurn::Ended(end) => self.book.settle(&planned, *end),
						KeptTurn::Holds => still_list.push(planned),
						KeptTurn::Open(carried) => open_list.push(self.checked(*carried)),
					}
				}
				drop(self.kept_list.replace(still_list));
				if open_list.is_empty() {
					return;
				}
				drop(join_all(open_list).await);
			}
		})
	}

	fn kept_turn<'call>(&'call self, planned: &'call Arc<PlannedCheck>) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let turn = match ListingOfNow::of(self.run).await {
				Ok(now) => now.turn(self.run, planned).await,
				Err(error) => KeptTurn::Ended(Box::new(CheckEnd::broken(format!(
					"cannot read the files again: {error}"
				)))),
			};
			match turn {
				KeptTurn::Ended(end) => self.book.settle(planned, *end),
				KeptTurn::Holds => self.book.settle_kept(planned),
				KeptTurn::Open(carried) => match self.book.blocked_by(planned) {
					Some(end) => self.book.settle(planned, end),
					None => self.checked(*carried).await,
				},
			}
		})
	}

	pub(crate) fn new(run: &'run CheckRun<'run>, book: CheckBook<'run>) -> Self {
		Self {
			book,
			kept_list: RefCell::default(),
			run,
			task_map: TaskMap::new(),
		}
	}

	fn policy_judged(&self, group: Vec<(Arc<PlannedCheck>, Carried)>) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			let mut open_map = BTreeMap::new();
			let mut planned_list = Vec::new();
			for (planned, carried) in group {
				self.book.started(&planned.check.name);
				drop(open_map.insert(planned.check.name.clone(), carried));
				planned_list.push(planned);
			}
			let job = PolicyJob { run: self.run };
			let mut end_map: BTreeMap<String, CheckEnd> =
				job.end_list(open_map).await.into_iter().collect();
			for planned in planned_list {
				if let Some(end) = end_map.remove(&planned.check.name) {
					self.book.settle(&planned, end);
				}
			}
		})
	}

	fn settle_known(&self) {
		for planned in &self.run.opened.check_list {
			match settled_end(self.run, planned) {
				Some(end) if can_be_asked_again(self.run, &end) => {
					self.kept_list.borrow_mut().push(Arc::clone(planned));
				}
				Some(end) => self.book.settle(planned, end),
				None => {}
			}
		}
	}

	fn unblocked(&self, id: &TaskId) -> Vec<Arc<PlannedCheck>> {
		let mut open_list = Vec::new();
		for planned in self.task_map.get(id).into_iter().flatten() {
			match self.book.blocked_by(planned).filter(|_| is_open(planned)) {
				Some(end) => self.book.settle(planned, end),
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

	fn run(&self, id: &TaskId, _stop: StopSignal, _held: u32) -> LocalFuture<'_, WorkEnd> {
		let task = id.clone();
		Box::pin(async move {
			if self.run.cut.is_due() {
				return WorkEnd::Stopped;
			}
			let (open_list, kept_list): (Vec<_>, Vec<_>) = self
				.unblocked(&task)
				.into_iter()
				.partition(|planned| is_open(planned));
			for planned in kept_list {
				self.kept_turn(&planned).await;
			}
			let (policy_list, other_list): (Vec<_>, Vec<_>) = open_list
				.into_iter()
				.filter_map(|planned| {
					let carried = self.carried(&planned)?;
					Some((planned, carried))
				})
				.partition(|(planned, _)| matches!(planned.check.kind, Kind::Policy(_)));
			if !policy_list.is_empty() {
				self.policy_judged(policy_list).await;
			}
			for (_, carried) in other_list {
				self.checked(carried).await;
			}
			WorkEnd::Passed
		})
	}
}
