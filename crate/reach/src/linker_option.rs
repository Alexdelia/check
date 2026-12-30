use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

const COMPILED_BY_LINKER_PREFIX: &[u8] = b"-flto";
const DRIVER_PREFIX: &[u8] = b"-Wl,";
const NEXT_OPTION: &[u8] = b"-Xlinker";
const REWIRING_NAME_LIST: [&[u8]; 8] = [
	b"dT",
	b"default-script",
	b"defsym",
	b"just-symbols",
	b"plugin",
	b"plugin-opt",
	b"script",
	b"wrap",
];
const SCRIPT_PREFIX: &[u8] = b"-T";

pub(crate) fn is_rewiring(argument: &[u8]) -> bool {
	let Some(option) = argument.strip_prefix(b"-") else {
		return false;
	};
	let name = option
		.strip_prefix(b"-")
		.unwrap_or(option)
		.split(|byte| *byte == b'=')
		.next()
		.unwrap_or_default();
	argument.starts_with(SCRIPT_PREFIX)
		|| argument.starts_with(COMPILED_BY_LINKER_PREFIX)
		|| REWIRING_NAME_LIST.contains(&name)
}

pub(crate) fn plain_argument_list(argument_list: &[OsString]) -> Vec<OsString> {
	let mut found = Vec::with_capacity(argument_list.len());
	for argument in argument_list {
		let text = argument.as_bytes();
		if text == NEXT_OPTION {
			continue;
		}
		match text.strip_prefix(DRIVER_PREFIX) {
			Some(option_list) => found.extend(
				option_list
					.split(|byte| *byte == b',')
					.map(|option| OsStr::from_bytes(option).to_owned()),
			),
			None => found.push(argument.clone()),
		}
	}
	found
}
