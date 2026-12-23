use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use clock::Clock;
use policy::{Policy, is_binary};

use crate::policy_ledger::{PolicyLedger, Sight, SightOutcome};
use crate::{PolicyTask, Reader};

pub(crate) struct PolicyPass<'task> {
	clock: &'task dyn Clock,
	next: AtomicUsize,
	reader: &'task Reader,
	sight_list: Mutex<Vec<Sight<'task>>>,
	target_list: Vec<Target<'task>>,
}

struct Target<'task> {
	path: &'task Path,
	policy_list: Vec<(usize, &'task Policy)>,
}

impl<'task> PolicyPass<'task> {
	pub(crate) fn ledger_map(self, thread_count: usize) -> BTreeMap<usize, PolicyLedger> {
		let helper_count = thread_count.min(self.target_list.len()).saturating_sub(1);
		thread::scope(|scope| {
			for _ in 0..helper_count {
				drop(thread::Builder::new().spawn_scoped(scope, || self.work()));
			}
			self.work();
		});
		let mut sight_list = self
			.sight_list
			.into_inner()
			.unwrap_or_else(PoisonError::into_inner);
		sight_list.sort_by_key(|sight| sight.path);
		let mut ledger_map: BTreeMap<usize, PolicyLedger> = BTreeMap::new();
		for sight in sight_list {
			ledger_map.entry(sight.task).or_default().add(sight);
		}
		ledger_map
	}

	pub(crate) fn new(
		task_list: &'task [PolicyTask],
		reader: &'task Reader,
		clock: &'task dyn Clock,
	) -> Self {
		Self {
			clock,
			next: AtomicUsize::new(0),
			reader,
			sight_list: Mutex::new(Vec::new()),
			target_list: target_list(task_list),
		}
	}

	fn sight(
		&self,
		target: &Target<'task>,
		task: usize,
		policy: &Policy,
		read: &Read,
	) -> Sight<'task> {
		let start = self.clock.elapsed();
		let outcome = match read {
			Read::Content {
				content: _,
				is_binary: true,
			} if policy.text_only() => SightOutcome::Passed,
			Read::Content {
				content,
				is_binary: _,
			} => SightOutcome::judged(policy, target.path, content),
			Read::Failed(cause) => SightOutcome::unread(target.path, cause),
		};
		Sight {
			duration: self.clock.elapsed().saturating_sub(start),
			outcome,
			path: target.path,
			task,
		}
	}

	fn work(&self) {
		let mut own_list = Vec::new();
		while let Some(target) = self
			.target_list
			.get(self.next.fetch_add(1, Ordering::Relaxed))
		{
			let read = Read::new((self.reader)(target.path));
			own_list.extend(
				target
					.policy_list
					.iter()
					.map(|&(task, policy)| self.sight(target, task, policy, &read)),
			);
		}
		self.sight_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.append(&mut own_list);
	}
}

enum Read {
	Content { content: Vec<u8>, is_binary: bool },
	Failed(String),
}

impl Read {
	fn new(read: io::Result<Option<Vec<u8>>>) -> Self {
		match read {
			Ok(Some(content)) => Self::Content {
				is_binary: is_binary(&content),
				content,
			},
			Ok(None) => Self::Failed("cannot read: it is not in the judged files".to_owned()),
			Err(cause) => Self::Failed(format!("cannot read: {cause}")),
		}
	}
}

fn target_list(task_list: &[PolicyTask]) -> Vec<Target<'_>> {
	let mut policy_map: BTreeMap<&Path, Vec<(usize, &Policy)>> = BTreeMap::new();
	for (task, asked) in task_list.iter().enumerate() {
		for path in &asked.path_list {
			let policy_list = policy_map.entry(path).or_default();
			if policy_list.last().is_none_or(|(last, _)| *last != task) {
				policy_list.push((task, &asked.policy));
			}
		}
	}
	policy_map
		.into_iter()
		.map(|(path, policy_list)| Target { path, policy_list })
		.collect()
}
