use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use setting::{FILE_PLACEHOLDER, ROOT_PLACEHOLDER};

use crate::relative_path::{clean, relative};

const ABSOLUTE_PLACEHOLDER: &str = "{root}/{file}";
const HERE: &str = "./";

#[derive(Debug)]
pub(crate) struct FileName {
	absolute: PathBuf,
	from_folder: PathBuf,
}

impl FileName {
	pub(crate) fn argument(&self) -> OsString {
		self.protected("")
	}

	pub(crate) fn new(root: &Path, folder: &Path, path: &Path) -> Self {
		Self {
			absolute: clean(&root.join(path)),
			from_folder: relative(path, folder),
		}
	}

	fn protected(&self, before: &str) -> OsString {
		let name = self.from_folder.as_os_str();
		if before.is_empty() && name.as_bytes().starts_with(b"-") {
			let mut protected = OsString::from(HERE);
			protected.push(name);
			protected
		} else {
			name.to_owned()
		}
	}
}

pub(crate) fn is_embedded(argument: &str) -> bool {
	argument != FILE_PLACEHOLDER && argument.contains(FILE_PLACEHOLDER)
}

pub(crate) fn rendered(argument: &str, root: &Path, name: Option<&FileName>) -> OsString {
	let mut text = OsString::new();
	let mut rest = argument;
	while let Some((before, value, after)) = next_value(rest, root, name) {
		text.push(before);
		text.push(value);
		rest = after;
	}
	text.push(rest);
	text
}

fn next_value<'text>(
	text: &'text str,
	root: &Path,
	name: Option<&FileName>,
) -> Option<(&'text str, OsString, &'text str)> {
	let (placeholder, before, after) = [ABSOLUTE_PLACEHOLDER, FILE_PLACEHOLDER, ROOT_PLACEHOLDER]
		.into_iter()
		.filter(|placeholder| name.is_some() || *placeholder == ROOT_PLACEHOLDER)
		.filter_map(|placeholder| {
			text.split_once(placeholder)
				.map(|(before, after)| (placeholder, before, after))
		})
		.min_by_key(|(_, before, _)| before.len())?;
	let value = match (placeholder, name) {
		(ABSOLUTE_PLACEHOLDER, Some(file)) => file.absolute.clone().into_os_string(),
		(FILE_PLACEHOLDER, Some(file)) => file.protected(before),
		_ => root.as_os_str().to_owned(),
	};
	Some((before, value, after))
}
