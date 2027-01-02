use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use lockfile::LockFile;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const DRAFT_EXTENSION: &str = "draft";
const LOCK_EXTENSION: &str = "lock";
const VERSION: u32 = 1;

pub(crate) type CheckMap<T> = BTreeMap<String, T>;

#[derive(Deserialize, Serialize)]
struct Content<T> {
	check_map: CheckMap<T>,
	version: u32,
}

pub(crate) fn exchange<T>(
	path: &Path,
	check: &str,
	change: impl FnOnce(Option<T>) -> Option<T>,
) -> io::Result<()>
where
	T: DeserializeOwned + Serialize,
{
	if let Some(folder) = path.parent() {
		fs::create_dir_all(folder)?;
	}
	let lock = LockFile::exclusive(&path.with_extension(LOCK_EXTENSION))?;
	let mut check_map: CheckMap<T> = read(path);
	if let Some(value) = change(check_map.remove(check)) {
		drop(check_map.insert(check.to_owned(), value));
	}
	let text = serde_json::to_vec(&Content {
		check_map,
		version: VERSION,
	})?;
	let draft = path.with_extension(DRAFT_EXTENSION);
	fs::write(&draft, text)?;
	fs::rename(draft, path)?;
	drop(lock);
	Ok(())
}

pub(crate) fn read<T>(path: &Path) -> CheckMap<T>
where
	T: DeserializeOwned,
{
	fs::read(path)
		.ok()
		.and_then(|text| serde_json::from_slice::<Content<T>>(&text).ok())
		.filter(|content| content.version == VERSION)
		.map_or_else(CheckMap::new, |content| content.check_map)
}
