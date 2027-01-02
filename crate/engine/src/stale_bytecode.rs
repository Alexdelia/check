use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::write_time::change_time;

pub(crate) const BYTECODE_FOLDER: &str = "__pycache__";
const DOT: u8 = b'.';
const SURE_AFTER: Duration = Duration::from_secs(1);

pub(crate) fn remove_stale_bytecode(source_list: &[PathBuf]) {
	let mut folder_map: BTreeMap<&Path, BTreeMap<&OsStr, &Path>> = BTreeMap::new();
	for source in source_list {
		if let (Some(folder), Some(stem)) = (source.parent(), source.file_stem()) {
			let _: Option<&Path> = folder_map.entry(folder).or_default().insert(stem, source);
		}
	}
	for (folder, source_map) in folder_map {
		for entry in fs::read_dir(folder.join(BYTECODE_FOLDER))
			.into_iter()
			.flatten()
			.flatten()
		{
			let name = entry.file_name();
			let source = source_of(&name).and_then(|stem| source_map.get(stem));
			if source.is_some_and(|known| is_stale(known, &entry.path())) {
				let _: Option<()> = fs::remove_file(entry.path()).ok();
			}
		}
	}
}

fn is_stale(source: &Path, bytecode: &Path) -> bool {
	let (Some(changed), Some(made)) = (change_time(source), change_time(bytecode)) else {
		return false;
	};
	made < changed.saturating_add(SURE_AFTER)
}

pub(crate) fn source_of(name: &OsStr) -> Option<&OsStr> {
	let byte_list = name.as_bytes();
	let end = byte_list.iter().position(|byte| *byte == DOT)?;
	byte_list.get(..end).map(OsStr::from_bytes)
}
