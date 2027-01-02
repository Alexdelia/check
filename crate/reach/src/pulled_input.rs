use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use crate::Link;
use crate::linker_option::named_value;
use crate::plain_argument::joined;

const LIBRARY_OPTION: &[u8] = b"-l";
const NAME_OPTION_LIST: [&[u8]; 8] = [
	b"e",
	b"entry",
	b"export-dynamic-symbol",
	b"fini",
	b"init",
	b"require-defined",
	b"u",
	b"undefined",
];
const PATTERN_MARK: &[u8] = b"*?[{\\";
const PATTERN_OPTION_LIST: [&[u8]; 2] = [b"export-dynamic-symbol", b"undefined-glob"];
const SHORT_NAME_OPTION_LIST: [&[u8]; 2] = [b"-e", b"-u"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PulledName<'link> {
	is_start: bool,
	text: &'link [u8],
}

impl<'link> PulledName<'link> {
	pub(crate) fn fits(&self, name: &[u8]) -> bool {
		if self.is_start {
			name.starts_with(self.text)
		} else {
			name == self.text
		}
	}

	fn new(text: &'link [u8], is_pattern: bool) -> Self {
		let end = text
			.iter()
			.position(|letter| is_pattern && PATTERN_MARK.contains(letter));
		Self {
			is_start: end.is_some(),
			text: end.and_then(|at| text.get(..at)).unwrap_or(text),
		}
	}
}

pub(crate) fn pulled_name_list(link: &Link) -> Vec<PulledName<'_>> {
	let mut rest = link
		.argument_list
		.iter()
		.map(|argument| argument.as_bytes());
	let mut found = Vec::new();
	while let Some(argument) = rest.next() {
		let option = named_value(argument);
		let is_pattern = option.is_some_and(|(name, _)| PATTERN_OPTION_LIST.contains(&name));
		let text = match option {
			Some((name, value)) if is_pattern || NAME_OPTION_LIST.contains(&name) => {
				value.or_else(|| rest.next())
			}
			_ => SHORT_NAME_OPTION_LIST
				.iter()
				.find_map(|short| argument.strip_prefix(*short)),
		};
		found.extend(text.map(|name| PulledName::new(name, is_pattern)));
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
