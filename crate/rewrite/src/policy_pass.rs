use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use clock::Clock;
use finding::Finding;
use policy::{Policy, is_binary};

use crate::policy_chain::chained_repair;
use crate::policy_ledger::{PolicyLedger, Sight};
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
	fn judged_list(&self, target: &Target<'task>, content: &[u8]) -> Vec<Sight<'task>> {
		let content_is_binary = is_binary(content);
		let mut sight_list: Vec<Sight<'task>> = target
			.policy_list
			.iter()
			.map(|&(task, policy)| {
				let start = self.clock.elapsed();
				let finding_list = if content_is_binary && policy.text_only() {
					Vec::new()
				} else {
					policy.judge(target.path, content)
				};
				Sight {
					change: None,
					duration: self.clock.elapsed().saturating_sub(start),
					finding_list,
					is_proven: true,
					path: target.path,
					task,
				}
			})
			.collect();
		self.repair(target, content, &mut sight_list);
		sight_list
	}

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

	fn repair(&self, target: &Target<'task>, content: &[u8], sight_list: &mut [Sight<'task>]) {
		let has_repairable = target
			.policy_list
			.iter()
			.zip(&*sight_list)
			.any(|((_, policy), sight)| policy.repairs() && !sight.finding_list.is_empty());
		if !has_repairable {
			return;
		}
		let start = self.clock.elapsed();
		let repair_list: Vec<(usize, &Policy)> = target
			.policy_list
			.iter()
			.copied()
			.filter(|(_, policy)| policy.repairs())
			.collect();
		let Some(repair) = chained_repair(target.path, content, &repair_list) else {
			return;
		};
		if let Some(sight) = sight_list
			.iter_mut()
			.find(|sight| sight.task == repair.task)
		{
			let spent = self.clock.elapsed().saturating_sub(start);
			sight.duration = sight.duration.saturating_add(spent);
			sight.change = Some(repair.change);
		}
	}

	fn work(&self) {
		let mut own_list = Vec::new();
		while let Some(target) = self
			.target_list
			.get(self.next.fetch_add(1, Ordering::Relaxed))
		{
			match content((self.reader)(target.path)) {
				Ok(content) => own_list.append(&mut self.judged_list(target, &content)),
				Err(cause) => own_list.append(&mut unread_list(target, &cause)),
			}
		}
		self.sight_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.append(&mut own_list);
	}
}

fn content(read: io::Result<Option<Vec<u8>>>) -> Result<Vec<u8>, String> {
	match read {
		Ok(Some(content)) => Ok(content),
		Ok(None) => Err("cannot read: it is not in the judged files".to_owned()),
		Err(cause) => Err(format!("cannot read: {cause}")),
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

fn unread_list<'task>(target: &Target<'task>, cause: &str) -> Vec<Sight<'task>> {
	target
		.policy_list
		.iter()
		.map(|&(task, _)| Sight {
			change: None,
			duration: Duration::ZERO,
			finding_list: vec![Finding::error(cause).at(target.path)],
			is_proven: false,
			path: target.path,
			task,
		})
		.collect()
}
