use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::path::Path;

use tree::Stamp;

const IGNORE_FILE: &str = ".gitignore";

pub(crate) fn copied_stamp(copy: &Path, origin: &Path) -> Option<Stamp> {
	let copied = followed(copy).ok()?;
	let found = followed(origin).ok()?;
	let stamp = Stamp::of(&found);
	let is_same = if copied.is_dir() {
		found.is_dir() && name_set(copy).ok()? == name_set(origin).ok()?
	} else {
		stamp.is_old_at(copied.modified().ok()?)
	};
	is_same.then_some(stamp)
}

fn followed(path: &Path) -> io::Result<Metadata> {
	fs::metadata(path).or_else(|_| fs::symlink_metadata(path))
}

fn name_set(folder: &Path) -> io::Result<BTreeSet<OsString>> {
	fs::read_dir(folder)?
		.map(|entry| entry.map(|found| found.file_name()))
		.filter(|name| name.as_ref().map_or(true, |known| known != IGNORE_FILE))
		.collect()
}
