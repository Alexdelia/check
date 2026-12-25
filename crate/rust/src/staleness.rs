use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Staleness {
	Fresh,
	Package(BTreeSet<PathBuf>),
	Target,
	Workspace,
}

impl Staleness {
	#[must_use]
	pub fn covers(&self, directory: &Path) -> bool {
		match self {
			Self::Fresh => false,
			Self::Package(directory_set) => directory_set.contains(directory),
			Self::Target | Self::Workspace => true,
		}
	}
}
