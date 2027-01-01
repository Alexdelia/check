use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::ShellRequest;
use crate::bookkeeping::is_bookkeeping;
use crate::caller_env::{caller_env, command_env};
use crate::git_folder::is_git;
use crate::git_setting::git_setting_list;
use crate::work_folder::WorkFolder;

const NIX_PATH: &str = "NIX_PATH";
const NO_PROMPT: &str = "00";
const PLAIN_LIST: [(&str, &str); 2] = [("NO_COLOR", "1"), ("TERM", "dumb")];

type Caller<'caller> = dyn Fn(&str) -> Option<OsString> + 'caller;

pub(crate) fn handed_env(
	request: &ShellRequest<'_>,
	work: &WorkFolder,
	caller: &Caller<'_>,
	store: &Path,
) -> BTreeMap<OsString, OsString> {
	let nix_path = caller(NIX_PATH)
		.filter(|_| !request.origin.is_flake())
		.map(|value| (OsString::from(NIX_PATH), value));
	let base: BTreeMap<OsString, OsString> = if request.origin.is_command() {
		command_env(caller)
			.into_iter()
			.chain(PLAIN_LIST.map(|(name, value)| (name.into(), value.into())))
			.collect()
	} else {
		nix_env(request, work, caller, store)
	};
	base.into_iter()
		.chain(nix_path)
		.chain(request.given_list.iter().cloned())
		.collect()
}

pub(crate) fn is_set_by_the_tool(
	name: &OsStr,
	value: &OsStr,
	handed: &BTreeMap<OsString, OsString>,
	given_list: &[(OsString, OsString)],
) -> bool {
	let is_given = given_list.iter().any(|(given, _)| given == name);
	let is_handed_back = handed.get(name).is_some_and(|known| known == value);
	is_given || !(is_handed_back || is_bookkeeping(name))
}

fn nix_env(
	request: &ShellRequest<'_>,
	work: &WorkFolder,
	caller: &Caller<'_>,
	store: &Path,
) -> BTreeMap<OsString, OsString> {
	let private_repository = [
		("GIT_DIR", work.git().into_os_string()),
		("GIT_WORK_TREE", request.root.as_os_str().to_owned()),
	]
	.into_iter()
	.filter(|_| !is_git(request.root));
	caller_env(caller, store)
		.into_iter()
		.chain(
			private_repository
				.chain([("GIT_TERMINAL_PROMPT", OsString::from(NO_PROMPT))])
				.map(|(name, value)| (OsString::from(name), value)),
		)
		.chain(git_setting_list(caller, &work.hook()))
		.collect()
}
