use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

const ANY: char = '*';

fn after<'text>(text: &'text [u8], literal: &[u8]) -> Option<&'text [u8]> {
	(0..=text.len())
		.filter_map(|start| text.get(start..))
		.find_map(|rest| rest.strip_prefix(literal))
}

pub(crate) fn is_exact(pattern: &str) -> bool {
	!pattern.contains(ANY)
}

pub(crate) fn matches(pattern: &str, name: &OsStr) -> bool {
	let Some((start, open)) = pattern.split_once(ANY) else {
		return name == pattern;
	};
	let (middle, end) = open.rsplit_once(ANY).unwrap_or(("", open));
	let Some(rest) = name.as_bytes().strip_prefix(start.as_bytes()) else {
		return false;
	};
	middle
		.split(ANY)
		.try_fold(rest, |text, literal| after(text, literal.as_bytes()))
		.is_some_and(|last| last.ends_with(end.as_bytes()))
}
