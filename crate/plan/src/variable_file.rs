use std::collections::BTreeSet;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use environment::Caller;
use setting::Check;
use workspace::ShellState;

use crate::named_file::{named_by_argument, named_under_root};

const ANY_TEXT: u8 = b'*';

pub(crate) fn shell_file_set(shell: &ShellState, root: &Path) -> BTreeSet<PathBuf> {
	let ShellState::Ready(env) = shell else {
		return BTreeSet::new();
	};
	env.variable_map
		.values()
		.flat_map(|value| named_under_root(value.as_bytes(), root))
		.collect()
}

pub(crate) fn variable_file_set(check: &Check, caller: &Caller, root: &Path) -> BTreeSet<PathBuf> {
	let folder_list = [check.directory.clone()];
	let own = check
		.env_map
		.values()
		.flat_map(|value| named_by_argument(value, &folder_list, root));
	let passed = caller
		.variable_map
		.iter()
		.filter(|&(name, _)| {
			check
				.pass_env_list
				.iter()
				.any(|wanted| covers(wanted.as_bytes(), name.as_bytes()))
		})
		.flat_map(|(_, value)| named_under_root(value.as_bytes(), root));
	own.chain(passed).collect()
}

fn covers(wanted: &[u8], name: &[u8]) -> bool {
	let mut part_list = wanted.splitn(2, |byte| *byte == ANY_TEXT);
	let start = part_list.next().unwrap_or_default();
	part_list.next().map_or(name == wanted, |end| {
		name.strip_prefix(start)
			.is_some_and(|rest| rest.ends_with(end))
	})
}
