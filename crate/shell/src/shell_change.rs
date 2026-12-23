use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::ShellEnv;
use crate::builder_noise::{is_builder_noise, output_name_list};
use crate::caller_env::{NO_CERTIFICATE, SEARCH_PATH};
use crate::handed_path::HandedPath;
use crate::random_seed::without_random_seed;
use crate::search_path::added_entry_list;

const COMPILER_FLAG_PREFIX: &[u8] = b"NIX_CFLAGS_COMPILE";
const DATA_SEARCH_PATH: &str = "XDG_DATA_DIRS";

pub(crate) fn shell_change(
	shell: &BTreeMap<OsString, OsString>,
	handed: &BTreeMap<OsString, OsString>,
) -> ShellEnv {
	let output_list = output_name_list(shell);
	let handed_path = HandedPath::of(handed);
	let added_list = |name| {
		added_entry_list(value_of(shell, name), value_of(handed, name))
			.into_iter()
			.map(|entry| PathBuf::from(handed_path.restored(entry)))
			.collect()
	};
	ShellEnv {
		data_path_list: added_list(DATA_SEARCH_PATH),
		path_list: added_list(SEARCH_PATH),
		variable_map: shell
			.iter()
			.filter(|&(name, value)| {
				!is_search_path(name)
					&& handed.get(name) != Some(value)
					&& !is_builder_noise(name)
					&& !output_list.contains(&name.as_os_str())
					&& value.as_os_str() != NO_CERTIFICATE
			})
			.filter_map(|(name, value)| {
				let kept = stable_value(name, handed_path.restored(value))?;
				Some((name.clone(), kept))
			})
			.collect(),
	}
}

fn is_search_path(name: &OsStr) -> bool {
	name == DATA_SEARCH_PATH || name == SEARCH_PATH
}

fn stable_value(name: &OsStr, value: OsString) -> Option<OsString> {
	if name.as_bytes().starts_with(COMPILER_FLAG_PREFIX) {
		without_random_seed(&value)
	} else {
		Some(value)
	}
}

fn value_of<'env>(env: &'env BTreeMap<OsString, OsString>, name: &str) -> &'env OsStr {
	env.get(OsStr::new(name))
		.map_or_default(OsString::as_os_str)
}
