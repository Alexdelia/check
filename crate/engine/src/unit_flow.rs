use std::cell::{OnceCell, RefCell};
use std::collections::BTreeSet;
use std::time::Duration;

use capture::LocalFuture;
use once::Key;
use tokio::sync::Notify;
use verdict::{JudgeEnd, Judgment, Subject, UnitEnd};

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::judged::Judged;
use crate::kept::{can_keep_part, kept_part};
use crate::movement::Watch;
use crate::worktree_memory::named_key;

const EVERY: Duration = Duration::from_millis(250);
const REST_PER_WORK: u32 = 4;

#[derive(Debug)]
pub(crate) struct UnitFlow {
	arrival: Notify,
	ended: RefCell<Judgment>,
	kept_set: RefCell<BTreeSet<Subject>>,
	refusal: OnceCell<String>,
}

impl UnitFlow {
	pub(crate) fn add(&self, end: UnitEnd) {
		self.ended.borrow_mut().add(end);
		self.arrival.notify_one();
	}

	fn mark(&self, judgment: &Judgment) {
		self.kept_set
			.borrow_mut()
			.extend(judgment.subject_iter().cloned());
	}

	pub(crate) fn new() -> Self {
		Self {
			arrival: Notify::new(),
			ended: RefCell::new(Judgment::without_unit(JudgeEnd::Judged, String::new())),
			kept_set: RefCell::default(),
			refusal: OnceCell::new(),
		}
	}

	fn open(&self) -> Judgment {
		self.ended.borrow().clone().without(&self.kept_set.borrow())
	}

	pub(crate) fn refusal(&self) -> Option<String> {
		self.refusal.get().cloned()
	}

	pub(crate) fn refuse(&self, cause: String) {
		let _: &String = self.refusal.get_or_init(|| cause);
	}
}

pub(crate) fn ended(job: &CheckJob<'_>, execution: &Execution<'_>, end: UnitEnd) {
	if job.is_stopped() {
		return;
	}
	if let Some((key, unit)) = failed_unit(job, &end) {
		let is_new = job
			.run
			.memory
			.failed_unit(&job.planned.check.name, key, unit);
		job.run.cut.failed(is_new);
	}
	execution.step.stopwatch.sign();
	execution.flow.add(end);
}

fn failed_unit(job: &CheckJob<'_>, end: &UnitEnd) -> Option<(Key, String)> {
	if let UnitEnd::Named(named) = end {
		let name = named.failure.as_ref().map(|_| named.name.clone())?;
		return Some((named_key(&job.ready.flight(), &name), name));
	}
	let UnitEnd::Failed(failed) = end else {
		return None;
	};
	let mut unit_iter = job.ready.run_list.iter();
	let unit = unit_iter.find(|unit| unit.subject == failed.subject)?;
	let path = failed.subject.path();
	let name = path.map_or_else(String::new, |known| known.display().to_string());
	Some((unit.key, name))
}

pub(crate) fn judged_beside_store<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: LocalFuture<'call, Judged>,
) -> LocalFuture<'call, Judged> {
	if job.ready.run_list.len() < 2 || !can_keep_part(job, execution) {
		return judged;
	}
	Box::pin(async move {
		tokio::select! {
			biased;
			ended = judged => ended,
			() = stored_as_they_end(job, execution) => Judged::broken("the store ended early".to_owned()),
		}
	})
}

pub(crate) fn kept_ended<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let flow = execution.flow;
		let open = flow.open();
		if open.subject_iter().next().is_none() || !can_keep_part(job, execution) {
			return;
		}
		let Ok(movement) = Watch::of(job, execution).movement().await else {
			return;
		};
		if !movement.unexplained_set().is_empty() {
			return;
		}
		let settled = open.without(&movement.doubtful_unit_set());
		let kept = settled.clone();
		let _: bool = kept_part(job, execution, Judged::from(settled)).await;
		flow.mark(&kept);
	})
}

fn stored_as_they_end<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let clock = job.run.session.clock();
		loop {
			execution.flow.arrival.notified().await;
			let begun = clock.elapsed();
			kept_ended(job, execution).await;
			let work = clock.elapsed().saturating_sub(begun);
			clock
				.sleep(EVERY.max(work.saturating_mul(REST_PER_WORK)))
				.await;
		}
	})
}
