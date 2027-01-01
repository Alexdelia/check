use std::collections::BTreeSet;
use std::path::PathBuf;

use tree::{GitError, WorktreeListing};

const ROUND_COUNT: usize = 2;

pub(crate) fn wrong_path_set(
	mut known: impl FnMut() -> Result<WorktreeListing, GitError>,
	mut asked: impl FnMut() -> Result<WorktreeListing, GitError>,
) -> Result<BTreeSet<PathBuf>, GitError> {
	let mut wrong = difference(&known()?, &asked()?);
	for _ in 1..ROUND_COUNT {
		if wrong.is_empty() {
			break;
		}
		let again = difference(&known()?, &asked()?);
		wrong.retain(|path| again.contains(path));
	}
	Ok(wrong)
}

fn difference(known: &WorktreeListing, asked: &WorktreeListing) -> BTreeSet<PathBuf> {
	let mut path_set = known.tree.difference(&asked.tree);
	path_set.extend(
		known
			.untracked_set
			.symmetric_difference(&asked.untracked_set)
			.cloned(),
	);
	path_set
}
