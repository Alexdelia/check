use std::cell::{OnceCell, RefCell};
use std::collections::BTreeSet;
use std::time::Duration;

use capture::LocalFuture;
use tokio::sync::Notify;
use verdict::{JudgeEnd, Judgment, Subject, UnitEnd};

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::judged::Judged;
use crate::kept::{can_keep_part, kept_part};
use crate::movement::Watch;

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
			ended: RefCell::new(Judgment {
				end: JudgeEnd::Judged,
				failed_list: Vec::new(),
				note: None,
				passed_list: Vec::new(),
				remark_list: Vec::new(),
				text: String::new(),
			}),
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
