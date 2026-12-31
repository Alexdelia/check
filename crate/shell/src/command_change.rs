use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::ShellEnv;
use crate::bookkeeping::is_bookkeeping;
use crate::builder_noise::is_session_noise;
use crate::caller_env::SEARCH_PATH;
use crate::handed_path::HandedPath;
use crate::search_path::entry_list;
use crate::shell_change::{search_path, shell_change};

const NIX_SHELL_LIST: [&str; 2] = ["outputs", "stdenv"];

pub(crate) fn command_change(
	shell: &BTreeMap<OsString, OsString>,
	handed: &BTreeMap<OsString, OsString>,
	root: &Path,
) -> ShellEnv {
	let handed_path = HandedPath::of(handed);
	let is_nix_shell = NIX_SHELL_LIST
		.iter()
		.all(|name| shell.contains_key(OsStr::new(name)));
	let variable_map = if is_nix_shell {
		shell_change(shell, handed).variable_map
	} else {
		shell
			.iter()
			.filter(|&(name, value)| {
				name.as_os_str() != SEARCH_PATH
					&& handed.get(name) != Some(value)
					&& !is_session_noise(name)
					&& !is_bookkeeping(name)
			})
			.map(|(name, value)| (name.clone(), handed_path.restored(value)))
			.collect()
	};
	ShellEnv {
		path_list: whole_path_list(search_path(shell), &handed_path, root),
		variable_map,
		..ShellEnv::default()
	}
}

fn whole_path_list(shell_path: &OsStr, handed_path: &HandedPath<'_>, root: &Path) -> Vec<PathBuf> {
	let mut path_list: Vec<PathBuf> = Vec::new();
	for entry in entry_list(shell_path) {
		let folder = root.join(handed_path.restored(entry));
		if !path_list.contains(&folder) {
			path_list.push(folder);
		}
	}
	path_list
}
