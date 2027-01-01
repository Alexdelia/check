use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use crate::Link;
use crate::linker_option::named_value;
use crate::plain_argument::joined;

const LIBRARY_OPTION: &[u8] = b"-l";
const NAME_OPTION_LIST: [&[u8]; 3] = [b"require-defined", b"u", b"undefined"];
const SHORT_NAME_OPTION: &[u8] = b"-u";

pub(crate) fn pulled_name_list(link: &Link) -> Vec<&[u8]> {
	let mut rest = link
		.argument_list
		.iter()
		.map(|argument| argument.as_bytes());
	let mut found = Vec::new();
	while let Some(argument) = rest.next() {
		let name = match named_value(argument) {
			Some((option, value)) if NAME_OPTION_LIST.contains(&option) => {
				value.or_else(|| rest.next())
			}
			_ => argument.strip_prefix(SHORT_NAME_OPTION),
		};
		found.extend(name);
	}
	found
}

pub(crate) fn whole_unfound_library(link: &Link) -> Option<&OsStr> {
	let mut is_whole = false;
	let mut saved_list = Vec::new();
	for argument in &link.argument_list {
		let text = argument.as_bytes();
		if let Some(name) = text.strip_prefix(LIBRARY_OPTION) {
			if is_whole && is_unfound(link, name) {
				return Some(argument);
			}
			continue;
		}
		match named_value(text).map(|(name, _)| name) {
			Some(b"no-whole-archive") => is_whole = false,
			Some(b"pop-state") => is_whole = saved_list.pop().unwrap_or(is_whole),
			Some(b"push-state") => saved_list.push(is_whole),
			Some(b"whole-archive") => is_whole = true,
			_ => {}
		}
	}
	None
}

fn is_unfound(link: &Link, name: &[u8]) -> bool {
	let file = joined(&[b":lib", name, b".a"]);
	link.unfound_list
		.iter()
		.any(|known| known.as_bytes() == name || *known == file)
}
