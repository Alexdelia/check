use std::collections::{BTreeSet, HashMap};
use std::io;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use finding::Finding;
use jiff::Timestamp;
use once::Key;
use plan::{PlanState, PlannedCheck, ReadyCheck, RecordedOutcome};
use setting::{CacheRule, UnitRule};
use verdict::{
	CheckMemory, FailedGroup, FailedUnit, Failure, Judgment, Recall, Subject, VerdictStore,
};
use workspace::Workspace;

use crate::opened::Opened;

#[derive(Debug)]
pub(crate) enum Recalled {
	Failed(Vec<Failure>),
	Passed(usize),
	Unknown,
}

#[derive(Clone, Debug)]
pub(crate) struct Keeping {
	pub has_failed: bool,
	pub judgment: Judgment,
	pub now: Timestamp,
	pub planned: Arc<PlannedCheck>,
	pub store: VerdictStore,
}

#[derive(Debug, Default)]
struct GroupMemo(Vec<(Arc<BTreeSet<Subject>>, Key)>);

impl GroupMemo {
	fn key(
		&mut self,
		memory: &CheckMemory,
		key_map: &HashMap<&Subject, Key>,
		group: &Arc<BTreeSet<Subject>>,
	) -> io::Result<Option<Key>> {
		if group.is_empty() {
			return Ok(None);
		}
		if let Some((_, known)) = self.0.iter().find(|(other, _)| Arc::ptr_eq(other, group)) {
			return Ok(Some(*known));
		}
		let unit_list: Vec<Key> = group
			.iter()
			.filter_map(|subject| key_map.get(subject).copied())
			.collect();
		let key = memory.keep_group(&unit_list)?;
		self.0.push((Arc::clone(group), key));
		Ok(Some(key))
	}
}

impl Keeping {
	fn keep_left_out(
		&self,
		memory: &mut CheckMemory,
		key_map: &HashMap<&Subject, Key>,
	) -> io::Result<()> {
		if !matches!(self.planned.check.unit, UnitRule::Directory(_)) {
			return Ok(());
		}
		let nothing = BTreeSet::new();
		for subject in &self.judgment.passed_list {
			if let Some(key) = key_map.get(subject) {
				let finding_set = self.judgment.left_out_map.get(subject).unwrap_or(&nothing);
				memory.keep_left_out(key, finding_set, self.now)?;
			}
		}
		Ok(())
	}

	pub(crate) fn keep_part(&self) -> io::Result<()> {
		let check = &self.planned.check;
		let PlanState::Ready(ready) = &self.planned.state else {
			return Ok(());
		};
		if check.cache == CacheRule::Never {
			return Ok(());
		}
		let key_map = key_map(ready);
		let mut memory = self.store.memory(&ready.identity, ready.age_limit)?;
		let passed_list: Vec<Key> = self
			.judgment
			.passed_list
			.iter()
			.filter_map(|subject| key_map.get(subject).copied())
			.chain(ready.binary_list.iter().copied())
			.collect();
		self.keep_left_out(&mut memory, &key_map)?;
		memory.keep_pass(&passed_list, self.now)?;
		let mut group_memo = GroupMemo::default();
		for failed in &self.judgment.failed_list {
			let Some(key) = key_map.get(&failed.subject) else {
				continue;
			};
			if !check.network && is_storable(ready, failed) {
				let failure = Failure {
					group: group_memo.key(&memory, &key_map, &failed.group)?,
					..failed.failure.clone()
				};
				memory.keep_failure(key, &failure)?;
			} else {
				memory.revoke(key)?;
			}
		}
		Ok(())
	}

	pub(crate) fn keep_whole(&self) -> io::Result<()> {
		let PlanState::Ready(ready) = &self.planned.state else {
			return Ok(());
		};
		self.keep_part()?;
		let mut record = ready.record.clone();
		record.passed = self.judgment.passed() && !self.has_failed;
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
	let key_list: Vec<Key> = ready.run_list.iter().map(|unit| unit.key).collect();
	let mut group = FailedGroup::new(&memory, key_list.iter().copied().collect(), now);
	let mut failure_list = Vec::new();
	for unit in &ready.run_list {
		match memory.recall(&unit.key, now)? {
			Recall::Failed(failure) if group.is_current(&failure)? => {
				failure_list.push(failure);
			}
			Recall::Expired | Recall::Failed(_) | Recall::Unknown => return Ok(Recalled::Unknown),
			Recall::Passed => {}
		}
	}
	let (outcome, answer) = if failure_list.is_empty() {
		let count = store.left_out_set(&key_list, now)?.len();
		(RecordedOutcome::Passed, Recalled::Passed(count))
	} else {
		(RecordedOutcome::Failed, Recalled::Failed(failure_list))
	};
	Ok(if planned.holds_record(store, workspace, outcome, now)? {
		answer
	} else {
		Recalled::Unknown
	})
}
