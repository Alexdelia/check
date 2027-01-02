use std::ffi::OsStr;

use setting::Check;

use crate::Caller;
use crate::name_pattern::matches;

pub const MESSAGE_FILE_VARIABLE: &str = "PRE_COMMIT_COMMIT_MSG_FILENAME";
const MESSAGE_HOOK: &str = "commit-msg";
const PUSH_HOOK: &str = "push";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PushVariable {
	FromRef,
	LocalBranch,
	RemoteBranch,
	RemoteName,
	ToRef,
}

impl PushVariable {
	const LIST: [Self; 5] = [
		Self::FromRef,
		Self::LocalBranch,
		Self::RemoteBranch,
		Self::RemoteName,
		Self::ToRef,
	];

	#[must_use]
	pub const fn name(self) -> &'static str {
		match self {
			Self::FromRef => "PRE_COMMIT_FROM_REF",
			Self::LocalBranch => "PRE_COMMIT_LOCAL_BRANCH",
			Self::RemoteBranch => "PRE_COMMIT_REMOTE_BRANCH",
			Self::RemoteName => "PRE_COMMIT_REMOTE_NAME",
			Self::ToRef => "PRE_COMMIT_TO_REF",
		}
	}
}

#[must_use]
pub fn takes_push_variable(check: &Check) -> bool {
	PushVariable::LIST.iter().any(|variable| {
		check
			.pass_env_list
			.iter()
			.any(|pattern| matches(pattern, OsStr::new(variable.name())))
	})
}

pub(crate) fn hook_warning_list(check: &Check, caller: &Caller) -> Vec<String> {
	PushVariable::LIST
		.iter()
		.map(|variable| (variable.name(), PUSH_HOOK))
		.chain([(MESSAGE_FILE_VARIABLE, MESSAGE_HOOK)])
		.filter(|(name, _)| {
			check.pass_env_list.iter().any(|given| given == name) && caller.variable(name).is_none()
		})
		.map(|(name, hook)| format!("{name} is only set in the {hook} hook"))
		.collect()
}
