use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

const COUNT: &str = "GIT_CONFIG_COUNT";
const HOOK_FOLDER_KEY: &str = "core.hooksPath";
const KEY_PREFIX: &str = "GIT_CONFIG_KEY_";
const PARAMETER: &str = "GIT_CONFIG_PARAMETERS";
const VALUE_PREFIX: &str = "GIT_CONFIG_VALUE_";

pub(crate) fn git_setting_list(
	caller: &dyn Fn(&str) -> Option<OsString>,
	hook_folder: &Path,
) -> Vec<(OsString, OsString)> {
	let entry_list: Vec<(OsString, OsString)> = (0..entry_count(caller))
		.map_while(|index| {
			let key = caller(&format!("{KEY_PREFIX}{index}"))?;
			let value = caller(&format!("{VALUE_PREFIX}{index}"))?;
			Some((key, value))
		})
		.chain([(HOOK_FOLDER_KEY.into(), hook_folder.into())])
		.collect();
	let count = entry_list.len().to_string();
	entry_list
		.into_iter()
		.enumerate()
		.flat_map(|(index, (key, value))| {
			[
				(OsString::from(format!("{KEY_PREFIX}{index}")), key),
				(OsString::from(format!("{VALUE_PREFIX}{index}")), value),
			]
		})
		.chain([
			(COUNT.into(), count.into()),
			(PARAMETER.into(), hook_folder_parameter(hook_folder)),
		])
		.collect()
}

pub(crate) fn is_git_setting(name: &str) -> bool {
	name == COUNT
		|| name == PARAMETER
		|| name.starts_with(KEY_PREFIX)
		|| name.starts_with(VALUE_PREFIX)
}

fn entry_count(caller: &dyn Fn(&str) -> Option<OsString>) -> usize {
	caller(COUNT)
		.and_then(|count| count.to_str()?.trim().parse().ok())
		.unwrap_or_default()
}

fn hook_folder_parameter(hook_folder: &Path) -> OsString {
	let quoted = hook_folder
		.as_os_str()
		.as_bytes()
		.split(|byte| *byte == b'\'')
		.map(OsStr::from_bytes)
		.collect::<Vec<_>>()
		.join(OsStr::new(r"'\''"));
	let mut parameter = OsString::from(format!("'{HOOK_FOLDER_KEY}="));
	parameter.push(quoted);
	parameter.push("'");
	parameter
}
