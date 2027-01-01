use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use shell::ShellEnv;

pub(crate) struct MovedValue<'given> {
	given_map: &'given BTreeMap<OsString, OsString>,
	moved_map: BTreeMap<OsString, OsString>,
}

impl<'given> MovedValue<'given> {
	pub(crate) fn into_map(self) -> BTreeMap<OsString, OsString> {
		let mut map = self.given_map.clone();
		map.extend(self.moved_map);
		map
	}

	pub(crate) fn iter(&self) -> impl Iterator<Item = (&'given OsStr, &OsStr)> {
		self.given_map.iter().map(|(name, value)| {
			(
				name.as_os_str(),
				self.moved_map.get(name).unwrap_or(value).as_os_str(),
			)
		})
	}

	pub(crate) fn new(
		given_map: &'given BTreeMap<OsString, OsString>,
		from: &Path,
		to: &Path,
	) -> Self {
		Self {
			given_map,
			moved_map: moved_map(given_map, from, to),
		}
	}
}

fn holds(value: &OsStr, folder: &[u8]) -> bool {
	let byte_list = value.as_bytes();
	let Some(first) = folder.first() else {
		return false;
	};
	byte_list
		.iter()
		.enumerate()
		.filter(|(_, byte)| *byte == first)
		.any(|(position, _)| {
			byte_list
				.get(position..)
				.is_some_and(|rest| rest.starts_with(folder))
		})
}

fn moved_map(
	given_map: &BTreeMap<OsString, OsString>,
	from: &Path,
	to: &Path,
) -> BTreeMap<OsString, OsString> {
	if from == to {
		return BTreeMap::new();
	}
	let tidy: PathBuf = from.components().collect();
	let concerned: BTreeMap<OsString, OsString> = given_map
		.iter()
		.filter(|(_, value)| holds(value, tidy.as_os_str().as_bytes()))
		.map(|(name, value)| (name.clone(), value.clone()))
		.collect();
	if concerned.is_empty() {
		return concerned;
	}
	ShellEnv {
		path_list: Vec::new(),
		variable_map: concerned,
		..ShellEnv::default()
	}
	.rebased(from, to)
	.variable_map
}
