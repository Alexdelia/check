use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Scope {
	pub touched_set: BTreeSet<PathBuf>,
	pub whole: Option<Whole>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Whole {
	DefaultBranch,
	Full,
	NoBase,
	NoGit,
}
