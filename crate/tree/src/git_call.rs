use std::ffi::{OsStr, OsString};
use std::path::Path;

use capture::{Call, Capture, Captured};

use crate::GitError;
use crate::git_env::{Config, config_argument_list, scrubbed};

pub(crate) fn captured(capture: &dyn Capture, call: &Call) -> Result<Captured, GitError> {
	capture
		.run(call)
		.map_err(|source| GitError::spawn(call, source))
}

pub(crate) fn configured_call(
	git_dir: &Path,
	root: Option<&Path>,
	config_list: &[Config],
	argument_list: &[&str],
) -> Call {
	let place_list = [
		Some(place("--git-dir=", git_dir)),
		root.map(|folder| place("--work-tree=", folder)),
	];
	scrubbed(
		Call::new("git", root.unwrap_or(git_dir))
			.argument_list(place_list.into_iter().flatten())
			.argument_list(config_argument_list(config_list))
			.argument_list(argument_list.iter().copied()),
	)
}

fn place(option: &str, path: &Path) -> OsString {
	[OsStr::new(option), path.as_os_str()].into_iter().collect()
}
