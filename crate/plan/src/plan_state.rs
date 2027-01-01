use crate::ReadyCheck;

#[derive(Clone, Debug)]
pub enum PlanState {
	Blocked(Block),
	Ready(Box<ReadyCheck>),
	Skipped(SkipReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Block {
	MissingFile(String),
	MissingProgram(Vec<String>),
	Shell,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SkipReason {
	NoFile,
	Offline,
	Skipped,
	Untouched,
	WithoutNix,
}
