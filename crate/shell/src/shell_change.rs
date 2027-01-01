use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::ShellEnv;
use crate::builder_noise::{is_builder_noise, output_name_list};
use crate::caller_env::{NO_CERTIFICATE, SEARCH_PATH};
use crate::handed_env::is_set_by_the_tool;
use crate::handed_path::HandedPath;
use crate::output_search_path::without_output_search_path;
use crate::random_seed::without_random_seed;
use crate::search_path::added_entry_list;

const COMPILER_FLAG_PREFIX: &[u8] = b"NIX_CFLAGS_COMPILE";
const LINKER_FLAG_PREFIX: &[u8] = b"NIX_LDFLAGS";

pub(crate) fn shell_change(
	shell: &BTreeMap<OsString, OsString>,
	handed: &BTreeMap<OsString, OsString>,
	given_list: &[(OsString, OsString)],
) -> ShellEnv {
	let output_list = output_name_list(shell);
	let handed_path = HandedPath::of(handed, given_list);
	let output_folder_list: Vec<&OsStr> = output_list
		.iter()
		.filter_map(|name| shell.get(*name))
		.map(OsString::as_os_str)
		.collect();
	ShellEnv {
		path_list: added_entry_list(search_path(shell), search_path(handed))
			.into_iter()
			.map(|entry| PathBuf::from(handed_path.restored(entry)))
			.collect(),
		variable_map: shell
			.iter()
			.filter(|&(name, value)| {
				name.as_os_str() != SEARCH_PATH
					&& is_set_by_the_tool(name, value, handed, given_list)
					&& !is_builder_noise(name)
					&& !output_list.contains(&name.as_os_str())
					&& value.as_os_str() != NO_CERTIFICATE
			})
			.filter_map(|(name, value)| {
				let kept = stable_value(name, handed_path.restored(value), &output_folder_list)?;
				Some((name.clone(), kept))
			})
			.collect(),
		..ShellEnv::default()
	}
}

pub(crate) fn search_path(env: &BTreeMap<OsString, OsString>) -> &OsStr {
	env.get(OsStr::new(SEARCH_PATH))
		.map_or_default(OsString::as_os_str)
}

fn stable_value(name: &OsStr, value: OsString, output_folder_list: &[&OsStr]) -> Option<OsString> {
	if name.as_bytes().starts_with(COMPILER_FLAG_PREFIX) {
		without_random_seed(&value)
	} else if name.as_bytes().starts_with(LINKER_FLAG_PREFIX) {
		without_output_search_path(&value, output_folder_list)
	} else {
		Some(value)
	}
}
