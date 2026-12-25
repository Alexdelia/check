use std::path::PathBuf;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OpenRequest {
	pub base: BaseRule,
	pub target: Target,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum BaseRule {
	#[default]
	Configured,
	Head,
	Remote,
	Revision(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Target {
	Commit(String),
	Index(Option<PathBuf>),
	Message(PathBuf),
	#[default]
	Worktree,
}
