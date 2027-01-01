use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};

use crate::caller_env::SEARCH_PATH;
use crate::path_boundary::{ends_path, starts_path};
use crate::search_path::entry_list;
use crate::spelling::plain_spelling;

const RESPELLED_START: &[u8] = b"//";

#[derive(Debug)]
pub(crate) struct HandedPath<'env> {
	path_list: Vec<&'env [u8]>,
	text_list: Vec<(&'env OsStr, OsString)>,
}

impl<'env> HandedPath<'env> {
	pub(crate) fn of(
		handed: &'env BTreeMap<OsString, OsString>,
		given_list: &[(OsString, OsString)],
	) -> Self {
		let is_given = |name: &OsStr| given_list.iter().any(|(given, _)| given == name);
		Self {
			path_list: handed
				.values()
				.flat_map(|value| entry_list(value))
				.map(OsStr::as_bytes)
				.filter(|entry| entry.starts_with(RESPELLED_START))
				.collect(),
			text_list: handed
				.iter()
				.filter(|&(name, _)| name != SEARCH_PATH && !is_given(name))
				.map(|(name, value)| (value.as_os_str(), plain_spelling(name, value)))
				.filter(|(value, plain)| value != plain)
				.collect(),
		}
	}

	pub(crate) fn restored(&self, value: &OsStr) -> OsString {
		if let Some((_, plain)) = self.text_list.iter().find(|(text, _)| *text == value) {
			return plain.clone();
		}
		let byte_list = value.as_bytes();
		OsString::from_vec(
			byte_list
				.iter()
				.enumerate()
				.filter(|&(position, _)| !self.starts_at(byte_list, position))
				.map(|(_, byte)| *byte)
				.collect(),
		)
	}

	fn starts_at(&self, value: &[u8], position: usize) -> bool {
		value
			.split_at_checked(position)
			.is_some_and(|(before, from)| {
				from.starts_with(RESPELLED_START)
					&& !before.ends_with(b":")
					&& !before.ends_with(b"/")
					&& starts_path(before)
					&& self
						.path_list
						.iter()
						.any(|path| from.strip_prefix(*path).is_some_and(ends_path))
			})
	}
}

fn is_respelled(entry: &OsStr) -> bool {
	entry.as_bytes().starts_with(RESPELLED_START)
}

pub(crate) fn plain_entry(entry: &OsStr) -> &OsStr {
	entry
		.as_bytes()
		.strip_prefix(b"/")
		.filter(|_| is_respelled(entry))
		.map_or(entry, OsStr::from_bytes)
}
