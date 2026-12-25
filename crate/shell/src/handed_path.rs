use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};

use crate::path_boundary::{ends_path, starts_path};
use crate::search_path::entry_list;

const RESPELLED_START: &[u8] = b"//";

#[derive(Debug)]
pub(crate) struct HandedPath<'env> {
	path_list: Vec<&'env [u8]>,
}

impl<'env> HandedPath<'env> {
	pub(crate) fn of(handed: &'env BTreeMap<OsString, OsString>) -> Self {
		Self {
			path_list: handed
				.values()
				.flat_map(|value| entry_list(value))
				.map(OsStr::as_bytes)
				.filter(|entry| entry.starts_with(RESPELLED_START))
				.collect(),
		}
	}

	pub(crate) fn restored(&self, value: &OsStr) -> OsString {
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
