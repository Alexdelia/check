use std::path::Path;

use policy::{FileState, Policy};

use crate::FileChange;

const ROUND_LIMIT: usize = 8;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PolicyRule<'task> {
	pub policy: &'task Policy,
	pub state: &'task FileState,
	pub task: usize,
}

#[derive(Debug)]
pub(crate) struct ChainedRepair {
	pub change: FileChange,
	pub task: usize,
}

pub(crate) fn chained_repair(
	path: &Path,
	judged: &[u8],
	rule_list: &[PolicyRule<'_>],
) -> Option<ChainedRepair> {
	let mut repaired: Option<Vec<u8>> = None;
	let mut first = None;
	for _ in 0..ROUND_LIMIT {
		let mut is_settled = true;
		for rule in rule_list {
			let current = repaired.as_deref().unwrap_or(judged);
			let next = rule
				.policy
				.repair(path, current, rule.state)
				.filter(|content| content != current);
			if next.is_some() {
				repaired = next;
				first = first.or(Some(rule.task));
				is_settled = false;
			}
		}
		if is_settled {
			return first.zip(repaired).map(|(task, content)| ChainedRepair {
				change: FileChange {
					content,
					judged: judged.to_vec(),
					path: path.to_path_buf(),
				},
				task,
			});
		}
	}
	None
}
