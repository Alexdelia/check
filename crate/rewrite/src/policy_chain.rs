use std::path::Path;

use policy::Policy;

use crate::FileChange;

const ROUND_LIMIT: usize = 8;

#[derive(Debug)]
pub(crate) struct ChainedRepair {
	pub change: FileChange,
	pub task: usize,
}

pub(crate) fn chained_repair(
	path: &Path,
	judged: &[u8],
	policy_list: &[(usize, &Policy)],
) -> Option<ChainedRepair> {
	let mut repaired: Option<Vec<u8>> = None;
	let mut first = None;
	for _ in 0..ROUND_LIMIT {
		let mut is_settled = true;
		for &(task, policy) in policy_list {
			let current = repaired.as_deref().unwrap_or(judged);
			let next = policy
				.repair(path, current)
				.filter(|content| content != current);
			if next.is_some() {
				repaired = next;
				first = first.or(Some(task));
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
