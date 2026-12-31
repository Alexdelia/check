use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use clock::{Clock as _, SystemClock};
use environment::Caller;
use tree::{Git, GitError, ListingMemory, WorktreeListing};

use crate::RepositoryFolder;
use crate::listing_check::wrong_path_set;

#[derive(Clone, Debug, Default)]
pub struct ListingSource {
	file: PathBuf,
	variable_map: BTreeMap<OsString, OsString>,
}

impl ListingSource {
	pub fn forget(&self) {
		let _: Option<()> = fs::remove_file(&self.file).ok();
	}

	pub fn listing(&self, git: &Git<'_>) -> Result<WorktreeListing, GitError> {
		git.worktree_tree_known(&ListingMemory {
			file: self.file.clone(),
			now: &now,
			variable: &|name| {
				self.variable_map
					.get(OsString::from(name).as_os_str())
					.cloned()
			},
		})
	}

	#[must_use]
	pub fn new(repository: &RepositoryFolder, root: &Path, caller: &Caller) -> Self {
		Self {
			file: repository.listing(root),
			variable_map: caller.variable_map.clone(),
		}
	}

	pub fn wrong_path_set(&self, git: &Git<'_>) -> Result<BTreeSet<PathBuf>, GitError> {
		wrong_path_set(|| self.listing(git), || git.worktree_tree())
	}
}

fn now() -> SystemTime {
	SystemTime::try_from(SystemClock::start().now()).unwrap_or(SystemTime::UNIX_EPOCH)
}
