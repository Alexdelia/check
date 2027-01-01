use std::path::PathBuf;

use crate::SettingRequest;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OpenRequest {
	pub base: BaseRule,
	pub is_forced: bool,
	pub is_full: bool,
	pub setting: SettingRequest,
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
