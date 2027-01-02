use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use lockfile::LockFile;
use workspace::RepositoryFolder;

use crate::admission::target_lane;

const GONE: &str = ".gone-";
const IGNORED: &str = "*\n";
const IGNORE_FILE: &str = ".gitignore";
const KEPT_COUNT: usize = 2;
const LIMIT: Duration = Duration::from_hours(14 * 24);
const USE_FOLDER: &str = ".check-use";

type UseMap = BTreeMap<OsString, SystemTime>;

pub(crate) struct TargetUse<'run> {
	pub check: &'run str,
	pub repository: &'run RepositoryFolder,
	pub target_dir: &'run Path,
}

impl TargetUse<'_> {
	pub(crate) fn begun(&self, moment: SystemTime) -> io::Result<()> {
		let mark = self.target_dir.join(USE_FOLDER);
		fs::create_dir_all(&mark)?;
		fs::write(mark.join(use_name(self.check)), [])?;
		let Some(family) = self.target_dir.parent() else {
			return Ok(());
		};
		if let Some(whole) = family.parent() {
			let ignore = whole.join(IGNORE_FILE);
			if !ignore.exists() {
				fs::write(ignore, IGNORED)?;
			}
		}
		for old in old_list(family, moment) {
			if old != self.target_dir {
				self.remove(&old);
			}
		}
		Ok(())
	}

	fn remove(&self, old: &Path) {
		let lane = self.repository.lane(&target_lane(old));
		drop(lane.parent().map(fs::create_dir_all));
		let Ok(Some(_held)) = LockFile::try_exclusive(&lane) else {
			return;
		};
		let gone = gone_path(old);
		let _: Option<()> = fs::rename(old, &gone)
			.and_then(|()| {
				if gone.is_dir() {
					fs::remove_dir_all(&gone)
				} else {
					fs::remove_file(&gone)
				}
			})
			.ok();
	}
}

fn entry_list(folder: &Path) -> Vec<PathBuf> {
	fs::read_dir(folder).map_or_default(|found| {
		found
			.filter_map(|entry| entry.ok().map(|known| known.path()))
			.collect()
	})
}

fn gone_path(old: &Path) -> PathBuf {
	let name = old.file_name().unwrap_or_default().to_string_lossy();
	if name.starts_with(GONE) {
		return old.to_path_buf();
	}
	old.with_file_name(format!("{GONE}{name}"))
}

fn old_list(family: &Path, moment: SystemTime) -> Vec<PathBuf> {
	let use_list: Vec<(PathBuf, UseMap)> = entry_list(family)
		.into_iter()
		.map(|folder| {
			let use_map = use_map(&folder);
			(folder, use_map)
		})
		.collect();
	let is_recent = |used: SystemTime| moment.duration_since(used).map_or(true, |age| age < LIMIT);
	let is_last = |check: &OsString, used: SystemTime| {
		use_list
			.iter()
			.filter_map(|(_, use_map)| use_map.get(check))
			.filter(|other| **other > used)
			.count()
			< KEPT_COUNT
	};
	use_list
		.iter()
		.filter(|(_, use_map)| {
			!use_map
				.iter()
				.any(|(check, used)| is_recent(*used) && is_last(check, *used))
		})
		.map(|(folder, _)| folder.clone())
		.collect()
}

fn use_map(folder: &Path) -> UseMap {
	entry_list(&folder.join(USE_FOLDER))
		.iter()
		.filter_map(|path| {
			let used = fs::metadata(path).ok()?.modified().ok()?;
			Some((path.file_name()?.to_owned(), used))
		})
		.collect()
}

fn use_name(check: &str) -> String {
	check.replace('/', "+")
}
