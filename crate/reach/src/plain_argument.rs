use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use crate::linker_option::{named_value, takes_a_file};

const DRIVER_PREFIX: &[u8] = b"-Wl,";
const FOLDER_NAME: &[u8] = b"library-path";
const FOLDER_OPTION: &[u8] = b"-L";
const LIBRARY_NAME: &[u8] = b"library";
const LIBRARY_OPTION: &[u8] = b"-l";
const NEXT_OPTION: &[u8] = b"-Xlinker";

pub(crate) fn plain_argument_list(argument_list: &[OsString]) -> Vec<OsString> {
	let mut rest = separate_list(argument_list).into_iter();
	let mut found = Vec::with_capacity(argument_list.len());
	while let Some(argument) = rest.next() {
		found.push(match joined_prefix(argument.as_bytes()) {
			Some((prefix, [])) => rest
				.next()
				.map_or(argument, |next| joined(&[&prefix, next.as_bytes()])),
			Some((prefix, value)) => joined(&[&prefix, value]),
			None => argument,
		});
	}
	found
}

pub(crate) fn joined(part_list: &[&[u8]]) -> OsString {
	OsStr::from_bytes(&part_list.concat()).to_owned()
}

fn joined_prefix(argument: &[u8]) -> Option<(Vec<u8>, &[u8])> {
	for option in [FOLDER_OPTION, LIBRARY_OPTION] {
		if let Some(value) = argument.strip_prefix(option) {
			return Some((option.to_vec(), value));
		}
	}
	let (name, value) = named_value(argument)?;
	let known = value.unwrap_or(&[]);
	match name {
		FOLDER_NAME => Some((FOLDER_OPTION.to_vec(), known)),
		LIBRARY_NAME => Some((LIBRARY_OPTION.to_vec(), known)),
		_ if takes_a_file(name) => Some(([b"--", name, b"="].concat(), known)),
		_ => None,
	}
}

fn separate_list(argument_list: &[OsString]) -> Vec<OsString> {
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
