use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RepairRule {
	Index(Option<PathBuf>),
	Never,
	Worktree,
}

impl RepairRule {
	pub(crate) fn index_file(&self) -> Option<&Path> {
		match self {
			Self::Index(index_file) => index_file.as_deref(),
			Self::Never | Self::Worktree => None,
		}
	}

	pub(crate) const fn tells_all(&self) -> bool {
		matches!(self, Self::Index(_))
	}
}
