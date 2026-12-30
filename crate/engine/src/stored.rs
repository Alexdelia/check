use std::collections::{BTreeSet, HashMap};
use std::io;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use finding::Finding;
use jiff::Timestamp;
use once::Key;
use plan::{PlanState, PlannedCheck, ReadyCheck, RecordedOutcome};
use setting::CacheRule;
use verdict::{FailedUnit, Failure, JudgeEnd, Judgment, Recall, Subject, VerdictStore};
use workspace::Workspace;

use crate::opened::Opened;

#[derive(Debug)]
pub(crate) enum Recalled {
	Failed(Vec<Failure>),
	Passed,
	Unknown,
}

#[derive(Clone, Debug)]
pub(crate) struct Keeping {
	pub judgment: Judgment,
	pub now: Timestamp,
	pub planned: Arc<PlannedCheck>,
	pub store: VerdictStore,
}

impl Keeping {
	pub(crate) fn keep(&self) -> io::Result<()> {
		let PlanState::Ready(ready) = &self.planned.state else {
			return Ok(());
		};
		if self.judgment.end != JudgeEnd::Judged {
			return Ok(());
		}
		let check = &self.planned.check;
		if check.cache != CacheRule::Never {
			let key_map = key_map(ready);
			let mut memory = self.store.memory(&ready.identity, ready.age_limit)?;
			let passed_list: Vec<Key> = self
				.judgment
				.passed_list
				.iter()
				.filter_map(|subject| key_map.get(subject).copied())
				.chain(ready.binary_list.iter().copied())
				.collect();
			memory.keep_pass(&passed_list, self.now)?;
			for failed in &self.judgment.failed_list {
				let Some(key) = key_map.get(&failed.subject) else {
					continue;
				};
				if !check.network && is_storable(ready, failed) {
					memory.keep_failure(key, &failed.failure)?;
				} else {
					memory.revoke(key)?;
				}
			}
		}
		let mut record = ready.record.clone();
		record.passed = self.judgment.passed() && ready.failed_list.is_empty();
		self.store.keep_run(&ready.work, &record, self.now)?;
		if record.passed {
			ready.outside.settle(&self.store, self.now)?;
		}
		Ok(())
	}
}

fn is_storable(ready: &ReadyCheck, failed: &FailedUnit) -> bool {
	let is_input = |finding: &Finding| {
		finding
			.path
			.as_ref()
			.is_some_and(|path| ready.input_set.contains(path))
	};
	failed.is_proven && failed.failure.finding_list.iter().any(is_input)
}

fn key_map(ready: &ReadyCheck) -> HashMap<&Subject, Key> {
	ready
		.run_list
		.iter()
		.map(|unit| (&unit.subject, unit.key))
		.collect()
}

pub(crate) fn unjudged_count(ready: &ReadyCheck, judgment: &Judgment) -> usize {
	let judged_set: BTreeSet<&Subject> = judgment
		.passed_list
		.iter()
		.chain(judgment.failed_list.iter().map(|failed| &failed.subject))
		.collect();
	ready
		.run_list
		.iter()
		.filter(|unit| !judged_set.contains(&unit.subject))
		.count()
}

pub(crate) fn recalled<'run>(
	opened: &'run Opened,
	planned: &'run Arc<PlannedCheck>,
	now: Timestamp,
) -> LocalFuture<'run, Recalled> {
	Box::pin(async move {
		let store = opened.store.clone();
		let known = Arc::clone(planned);
		let workspace = Arc::clone(&opened.workspace);
		on_thread(move || recall_all(&store, &known, &workspace, now))
			.await
			.and_then(|recalled| recalled)
			.unwrap_or(Recalled::Unknown)
	})
}

fn recall_all(
	store: &VerdictStore,
	planned: &PlannedCheck,
	workspace: &Workspace,
	now: Timestamp,
) -> io::Result<Recalled> {
	let PlanState::Ready(ready) = &planned.state else {
		return Ok(Recalled::Unknown);
	};
	if planned.check.cache == CacheRule::Never {
		return Ok(Recalled::Unknown);
	}
	let memory = store.memory(&ready.identity, ready.age_limit)?;
	let mut failure_list = Vec::new();
	for unit in &ready.run_list {
		match memory.recall(&unit.key, now)? {
			Recall::Expired | Recall::Unknown => return Ok(Recalled::Unknown),
			Recall::Failed(failure) => failure_list.push(failure),
			Recall::Passed => {}
		}
	}
	let (outcome, answer) = if failure_list.is_empty() {
		(RecordedOutcome::Passed, Recalled::Passed)
	} else {
		(RecordedOutcome::Failed, Recalled::Failed(failure_list))
	};
	Ok(if planned.holds_record(store, workspace, outcome)? {
		answer
	} else {
		Recalled::Unknown
	})
}
