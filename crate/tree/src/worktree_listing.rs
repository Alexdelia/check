use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::Tree;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WorktreeListing {
	pub tree: Tree,
	pub untracked_set: BTreeSet<PathBuf>,
}
