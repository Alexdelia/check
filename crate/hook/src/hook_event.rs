use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HookEvent {
	CommitMsg,
	PreCommit,
	PreMergeCommit,
	PrePush,
}

impl HookEvent {
	#[must_use]
	pub fn from_name(name: &str) -> Option<Self> {
		Self::list().into_iter().find(|event| event.name() == name)
	}

	pub(crate) fn hook_path(self, directory: &Path) -> PathBuf {
		directory.join(self.name())
	}

	pub(crate) fn legacy_path(self, directory: &Path) -> PathBuf {
		directory.join(format!("{name}.legacy", name = self.name()))
	}

	#[must_use]
	pub const fn list() -> [Self; 4] {
		[
			Self::CommitMsg,
			Self::PreCommit,
			Self::PreMergeCommit,
			Self::PrePush,
		]
	}

	#[must_use]
	pub const fn name(self) -> &'static str {
		match self {
			Self::CommitMsg => "commit-msg",
			Self::PreCommit => "pre-commit",
			Self::PreMergeCommit => "pre-merge-commit",
			Self::PrePush => "pre-push",
		}
	}
}
