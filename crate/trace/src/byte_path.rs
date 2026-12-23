use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Component, Path, PathBuf};

pub(crate) const SEPARATOR: u8 = b'/';

pub(crate) fn has_parent_step(path: &[u8]) -> bool {
	path.windows(3).any(|window| window == b"/..")
}

pub(crate) fn is_absolute(path: &[u8]) -> bool {
	path.first() == Some(&SEPARATOR)
}

pub(crate) fn joined(folder: &[u8], name: &[u8]) -> Vec<u8> {
	if folder.is_empty() || is_absolute(name) {
		name.to_vec()
	} else if name.is_empty() {
		folder.to_vec()
	} else {
		[folder, b"/", name].concat()
	}
}

pub(crate) fn lexical(path: &[u8]) -> PathBuf {
	Path::new(OsStr::from_bytes(path))
		.components()
		.fold(PathBuf::new(), |mut clean, component| {
			match component {
				Component::CurDir => {}
				Component::ParentDir => {
					let _stepped_up = clean.pop();
				}
				Component::Normal(_) | Component::Prefix(_) | Component::RootDir => {
					clean.push(component);
				}
			}
			clean
		})
}

pub(crate) fn normal(path: Vec<u8>) -> Vec<u8> {
	let is_normal = path.len() == 1
		|| (path.last() != Some(&SEPARATOR)
			&& !path
				.windows(2)
				.any(|window| matches!(window, b"//" | b"/.")));
	if is_normal {
		return path;
	}
	let mut clean = Vec::with_capacity(path.len());
	for name in path
		.split(|byte| *byte == SEPARATOR)
		.filter(|name| !matches!(*name, b"" | b"."))
	{
		clean.push(SEPARATOR);
		clean.extend_from_slice(name);
	}
	if clean.is_empty() {
		clean.push(SEPARATOR);
	}
	clean
}

pub(crate) fn parent(path: &[u8]) -> &[u8] {
	let length = path
		.iter()
		.rposition(|byte| *byte == SEPARATOR)
		.unwrap_or_default();
	path.get(..length).unwrap_or_default()
}

pub(crate) fn parent_folder(path: &[u8]) -> Vec<u8> {
	if parent(path).is_empty() && is_absolute(path) {
		vec![SEPARATOR]
	} else {
		parent(path).to_vec()
	}
}

pub(crate) fn path_buf(path: Vec<u8>) -> PathBuf {
	PathBuf::from(OsString::from_vec(path))
}
