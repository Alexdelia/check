use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::ShellEnv;
use crate::builder_noise::is_session_noise;
use crate::caller_env::SEARCH_PATH;
use crate::handed_env::is_set_by_the_tool;
use crate::handed_path::{HandedPath, plain_entry};
use crate::search_path::entry_list;
use crate::shell_change::{search_path, shell_change};

const NIX_SHELL_LIST: [&str; 2] = ["outputs", "stdenv"];

pub(crate) fn command_change(
	shell: &BTreeMap<OsString, OsString>,
	handed: &BTreeMap<OsString, OsString>,
	given_list: &[(OsString, OsString)],
	root: &Path,
) -> ShellEnv {
	let handed_path = HandedPath::of(handed, given_list);
	let is_nix_shell = NIX_SHELL_LIST
		.iter()
		.all(|name| shell.contains_key(OsStr::new(name)));
	let variable_map = if is_nix_shell {
		shell_change(shell, handed, given_list).variable_map
	} else {
		shell
			.iter()
			.filter(|&(name, value)| {
				name.as_os_str() != SEARCH_PATH
					&& is_set_by_the_tool(name, value, handed, given_list)
					&& !is_session_noise(name)
			})
			.map(|(name, value)| (name.clone(), handed_path.restored(value)))
			.collect()
	};
	ShellEnv {
		path_list: folder_list(&entry_list(search_path(shell)), &handed_path, root),
		tool_folder_list: Some(folder_list(
			&own_entry_list(search_path(shell), search_path(handed)),
			&handed_path,
			root,
		)),
		variable_map,
		..ShellEnv::default()
	}
}

fn folder_list(entry_list: &[&OsStr], handed_path: &HandedPath<'_>, root: &Path) -> Vec<PathBuf> {
	let mut path_list: Vec<PathBuf> = Vec::new();
	for entry in entry_list {
		let folder = root.join(handed_path.restored(entry));
		if !path_list.contains(&folder) {
			path_list.push(folder);
		}
	}
	path_list
}

fn own_entry_list<'path>(shell_path: &'path OsStr, handed_path: &'path OsStr) -> Vec<&'path OsStr> {
	let shell_list = entry_list(shell_path);
	let handed_list = entry_list(handed_path);
	let plain_list: Vec<&OsStr> = handed_list.iter().map(|entry| plain_entry(entry)).collect();
	let own_list: Vec<&OsStr> = shell_list
		.iter()
		.filter(|entry| !handed_list.contains(entry))
		.copied()
		.collect();
	let is_spelling_lost = own_list.len() == shell_list.len()
		&& plain_list.iter().all(|entry| own_list.contains(entry));
	if is_spelling_lost {
		own_list
			.into_iter()
			.filter(|entry| !plain_list.contains(entry))
			.collect()
	} else {
		own_list
	}
}
