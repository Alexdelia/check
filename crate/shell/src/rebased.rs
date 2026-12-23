use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

use crate::ShellEnv;
use crate::path_boundary::{ends_path, starts_path};

impl ShellEnv {
	#[must_use]
	pub fn rebased(&self, from: &Path, to: &Path) -> Self {
		let moved_path = |path: &PathBuf| PathBuf::from(moved(path.as_os_str(), from, to));
		Self {
			data_path_list: self.data_path_list.iter().map(moved_path).collect(),
			path_list: self.path_list.iter().map(moved_path).collect(),
			variable_map: self
				.variable_map
				.iter()
				.map(|(name, value)| (name.clone(), moved(value, from, to)))
				.collect(),
		}
	}
}

fn moved(value: &OsStr, from: &Path, to: &Path) -> OsString {
	let byte_list = value.as_bytes();
	let folder = from.as_os_str().as_bytes();
	let mut result = Vec::with_capacity(byte_list.len());
	let mut position = 0_usize;
	while let Some(rest) = byte_list.get(position..).filter(|rest| !rest.is_empty()) {
		let found = rest.strip_prefix(folder).filter(|after| {
			!folder.is_empty()
				&& ends_path(after)
				&& starts_path(byte_list.get(..position).unwrap_or_default())
		});
		if found.is_some() {
			result.extend_from_slice(to.as_os_str().as_bytes());
			position = position.saturating_add(folder.len());
		} else {
			result.extend(rest.first());
			position = position.saturating_add(1);
		}
	}
	OsString::from_vec(result)
}
