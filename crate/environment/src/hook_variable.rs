use std::ffi::OsStr;

use setting::Check;

use crate::Caller;
use crate::name_pattern::matches;

pub const MESSAGE_FILE_VARIABLE: &str = "PRE_COMMIT_COMMIT_MSG_FILENAME";
const BOTH_HOOKS: &str = "the push and commit-msg hooks";
const MESSAGE_HOOK: &str = "the commit-msg hook";
const PUSH_HOOK: &str = "the push hook";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PushVariable {
	FromRef,
	LocalBranch,
	RemoteBranch,
	RemoteName,
	RemoteUrl,
	ToRef,
}

impl PushVariable {
	const LIST: [Self; 6] = [
		Self::FromRef,
		Self::LocalBranch,
		Self::RemoteBranch,
		Self::RemoteName,
		Self::RemoteUrl,
		Self::ToRef,
	];

	#[must_use]
	pub const fn name(self) -> &'static str {
		match self {
			Self::FromRef => "PRE_COMMIT_FROM_REF",
			Self::LocalBranch => "PRE_COMMIT_LOCAL_BRANCH",
			Self::RemoteBranch => "PRE_COMMIT_REMOTE_BRANCH",
			Self::RemoteName => "PRE_COMMIT_REMOTE_NAME",
			Self::RemoteUrl => "PRE_COMMIT_REMOTE_URL",
			Self::ToRef => "PRE_COMMIT_TO_REF",
		}
	}
}

#[must_use]
pub fn judges_pushed_ref(check: &Check, caller: &Caller) -> bool {
	is_pushing(caller) && takes_push_variable(check)
}

#[must_use]
pub fn takes_push_variable(check: &Check) -> bool {
	check
		.pass_env_list
		.iter()
		.any(|pattern| names_push_variable(pattern))
}

pub(crate) fn hook_warning_list(check: &Check, caller: &Caller) -> Vec<String> {
	let is_given = |pattern: &String| {
		caller
			.variable_map
			.keys()
			.any(|name| matches(pattern, name))
	};
	check
		.pass_env_list
		.iter()
		.filter(|pattern| !is_given(pattern))
		.filter_map(|pattern| {
			let hook = match (
				names_push_variable(pattern),
				matches(pattern, OsStr::new(MESSAGE_FILE_VARIABLE)),
			) {
				(true, true) => BOTH_HOOKS,
				(true, false) if is_pushing(caller) => return None,
				(true, false) => PUSH_HOOK,
				(false, true) => MESSAGE_HOOK,
				(false, false) => return None,
			};
			Some(format!("{pattern} is only set in {hook}"))
		})
		.collect()
}

fn is_pushing(caller: &Caller) -> bool {
	PushVariable::LIST
		.iter()
		.any(|variable| caller.variable(variable.name()).is_some())
}

fn names_push_variable(pattern: &str) -> bool {
	PushVariable::LIST
		.iter()
		.any(|variable| matches(pattern, OsStr::new(variable.name())))
}
