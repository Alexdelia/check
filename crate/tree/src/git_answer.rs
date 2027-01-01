use std::collections::BTreeSet;

use crate::git_listing::{Status, complete, matching_status_call, status};
use crate::record::record_list;
use crate::{Git, GitError};

#[derive(Debug, Default)]
pub(crate) struct GitAnswer {
	pub doubtful_set: BTreeSet<Vec<u8>>,
	pub has_nested: bool,
	pub ignored_set: BTreeSet<Vec<u8>>,
	pub untracked_set: BTreeSet<Vec<u8>>,
}

impl GitAnswer {
	pub(crate) fn about(git: &Git<'_>, path_list: &[&str]) -> Result<Self, GitError> {
		let place_list: Vec<String> = path_list
			.iter()
			.map(|path| format!(":(top,literal){path}"))
			.collect();
		let call = matching_status_call(git, &place_list);
		let captured = complete(&call, git.passed(&call)?)?;
		let mut answer = Self::default();
		for record in record_list(&captured.stdout) {
			match status(record).ok_or_else(|| GitError::output(&call))? {
				Status::Doubtful(path) => {
					let _: bool = answer.doubtful_set.insert(path.to_vec());
				}
				Status::Ignored(path) => {
					let _: bool = answer.ignored_set.insert(path.to_vec());
				}
				Status::Nested => answer.has_nested = true,
				Status::Settled => {}
				Status::Untracked(path) => {
					let _: bool = answer.untracked_set.insert(path.to_vec());
				}
			}
		}
		Ok(answer)
	}

	pub(crate) fn whole(git: &Git<'_>) -> Result<Self, GitError> {
		Self::about(git, &[])
	}
}
