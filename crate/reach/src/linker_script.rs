use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

const COMMENT_END: &[u8] = b"*/";
const COMMENT_START: &[u8] = b"/*";
const FILE_COMMAND_LIST: [&[u8]; 3] = [b"AS_NEEDED", b"GROUP", b"INPUT"];

pub(crate) fn linked_name_list(script: &[u8]) -> Vec<OsString> {
	let text = without_comment(script);
	let mut found = Vec::new();
	let mut is_file_list = Vec::new();
	let mut word: &[u8] = &[];
	for part in text.split_inclusive(|byte| is_end(*byte)) {
		let (name, end) = match part {
			[name @ .., end] if is_end(*end) => (name, *end),
			name => (name, b' '),
		};
		if !name.is_empty() {
			word = name;
		}
		let is_file = end != b'(' && is_file_list.last() == Some(&true);
		if is_file && !name.is_empty() && !is_command(name) {
			found.push(OsStr::from_bytes(name).to_owned());
		}
		if end == b'(' {
			is_file_list.push(is_command(word));
		}
		if end == b')' {
			let _: Option<bool> = is_file_list.pop();
		}
	}
	found
}

fn is_command(name: &[u8]) -> bool {
	FILE_COMMAND_LIST.contains(&name)
}

const fn is_end(byte: u8) -> bool {
	byte.is_ascii_whitespace() || matches!(byte, b'(' | b')' | b',' | b';' | b'"')
}

fn position(text: &[u8], part: &[u8]) -> Option<usize> {
	text.windows(part.len()).position(|found| found == part)
}

fn without_comment(script: &[u8]) -> Vec<u8> {
	let mut found = Vec::with_capacity(script.len());
	let mut rest = script;
	while let Some(start) = position(rest, COMMENT_START) {
		let (before, comment) = rest.split_at(start);
		found.extend_from_slice(before);
		found.push(b' ');
		let inner = comment.get(COMMENT_START.len()..).unwrap_or(&[]);
		rest = position(inner, COMMENT_END)
			.and_then(|end| inner.get(end.checked_add(COMMENT_END.len())?..))
			.unwrap_or(&[]);
	}
	found.extend_from_slice(rest);
	found
}
