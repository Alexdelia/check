use std::collections::BTreeMap;
use std::fs::{DirEntry, remove_dir};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use cli_core::lockfile::LockFile;
use cli_core::once::Store;
use jiff::Timestamp;
use judge::sweep as sweep_profile;
use workspace::CacheFolder;

use crate::cached_repository::CachedRepository;
use crate::folder_content::{byte_count, entry_list, newest_change, removed};

const DRAFT_FOLDER: &str = "draft";
const LANE_FOLDER: &str = "lane";
const LISTING_FOLDER: &str = "listing";
const LOCK_EXTENSION: &str = "lock";
const LOCK_NAME: &str = "lock";
const PROFILE_FOLDER: &str = "profile";
const SCAN_FOLDER: &str = "scan";
const SELECTION_FOLDER: &str = "selection";
const SHELL_ENVIRONMENT: &str = "json";
const SHELL_FOLDER: &str = "shell";
const SNAPSHOT_FOLDER: &str = "snapshot";
const SNAPSHOT_INDEX: &str = "index";
const SNAPSHOT_TURN: &str = "turn";
const TARGET_FOLDER: &str = "target";
const TEMPORARY_AGE: Duration = Duration::from_hours(24);
const TEMPORARY_FOLDER: &str = "temporary";
const TREE_FOLDER: &str = "tree";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Swept {
	pub byte_count: u64,
	pub held_list: Vec<PathBuf>,
}

impl Swept {
	const fn add(&mut self, byte_count: u64) {
		self.byte_count = self.byte_count.saturating_add(byte_count);
	}
}

#[derive(Clone, Copy, Debug)]
struct Age {
	limit: SystemTime,
	temporary_limit: SystemTime,
}

impl Age {
	fn new(now: Timestamp, unused_for: Duration) -> Self {
		Self {
			limit: before(now, unused_for),
			temporary_limit: before(now, unused_for.max(TEMPORARY_AGE)),
		}
	}
}

pub(crate) fn sweep(
	cache: &CacheFolder,
	now: Timestamp,
	unused_for: Duration,
) -> io::Result<Swept> {
	let mut swept = Swept::default();
	let report = Store::open(&cache.verdict()).sweep(now, unused_for)?;
	swept.add(report.removed.byte_count);
	let age = Age::new(now, unused_for);
	for repository in CachedRepository::list(cache) {
		sweep_snapshot(&repository.folder.join(SNAPSHOT_FOLDER), age, &mut swept)?;
		sweep_shell(&repository.folder.join(SHELL_FOLDER), age, &mut swept)?;
		sweep_temporary(&repository.folder.join(TEMPORARY_FOLDER), age, &mut swept)?;
		sweep_lane(&repository.folder.join(LANE_FOLDER), age)?;
		for name in [
			LISTING_FOLDER,
			SCAN_FOLDER,
			SELECTION_FOLDER,
			TARGET_FOLDER,
			TREE_FOLDER,
		] {
			sweep_note(&repository.folder.join(name), age, &mut swept)?;
		}
		sweep_coverage(&repository.folder.join(PROFILE_FOLDER), age, &mut swept);
		drop_if_empty(&repository.folder.join(DRAFT_FOLDER));
		repository.remove_if_empty();
	}
	Ok(swept)
}

pub(crate) fn sweep_apart(
	root: &Path,
	now: Timestamp,
	unused_for: Duration,
	swept: &mut Swept,
) -> io::Result<()> {
	for repository in entry_list(root) {
		sweep_snapshot(&repository.path(), Age::new(now, unused_for), swept)?;
	}
	drop_if_empty(root);
	Ok(())
}

fn before(now: Timestamp, age: Duration) -> SystemTime {
	SystemTime::try_from(now)
		.unwrap_or(SystemTime::UNIX_EPOCH)
		.checked_sub(age)
		.unwrap_or(SystemTime::UNIX_EPOCH)
}

fn drop_if_empty(folder: &Path) {
	let _: Option<()> = remove_dir(folder).ok();
}

fn is_older(path: &Path, limit: SystemTime) -> bool {
	newest_change(path).is_some_and(|changed| changed < limit)
}

fn shell_group(folder: &Path) -> BTreeMap<String, Vec<PathBuf>> {
	let mut group_map: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
	for entry in entry_list(folder) {
		let name = entry.file_name().to_string_lossy().into_owned();
		let key = name.split('.').next().unwrap_or_default().to_owned();
		group_map.entry(key).or_default().push(entry.path());
	}
	group_map
}

fn sweep_coverage(folder: &Path, age: Age, swept: &mut Swept) {
	let before = byte_count(folder);
	sweep_profile(folder, age.limit);
	swept.add(before.saturating_sub(byte_count(folder)));
	for shard in entry_list(folder) {
		drop_if_empty(&shard.path());
	}
	drop_if_empty(folder);
}

fn sweep_lane(folder: &Path, age: Age) -> io::Result<()> {
	for path in entry_list(folder).iter().map(DirEntry::path) {
		if is_older(&path, age.limit) {
			let _: bool = LockFile::remove_if_free(&path)?;
		}
	}
	drop_if_empty(folder);
	Ok(())
}

fn sweep_note(folder: &Path, age: Age, swept: &mut Swept) -> io::Result<()> {
	for path in entry_list(folder).iter().map(DirEntry::path) {
		if is_older(&path, age.limit) {
			swept.add(removed(&path)?);
		}
	}
	drop_if_empty(folder);
	Ok(())
}

fn sweep_shell(folder: &Path, age: Age, swept: &mut Swept) -> io::Result<()> {
	for (key, path_list) in shell_group(folder) {
		if !path_list.iter().all(|path| is_older(path, age.limit)) {
			continue;
		}
		let lock_path = folder.join(format!("{key}.{LOCK_EXTENSION}"));
		let Some(lock) = LockFile::try_exclusive(&lock_path)? else {
			swept.held_list.push(folder.to_path_buf());
			continue;
		};
		let environment = folder.join(format!("{key}.{SHELL_ENVIRONMENT}"));
		swept.add(removed(&environment)?);
		for path in path_list.iter().filter(|path| **path != lock_path) {
			swept.add(removed(path)?);
		}
		drop(lock);
		let _: bool = LockFile::remove_if_free(&lock_path)?;
	}
	drop_if_empty(folder);
	Ok(())
}

fn sweep_snapshot(folder: &Path, age: Age, swept: &mut Swept) -> io::Result<()> {
	for directory in entry_list(folder)
		.iter()
		.map(DirEntry::path)
		.filter(|path| path.is_dir())
	{
		if !is_older(&directory, age.limit) {
			continue;
		}
		let turn_path = directory.with_extension(SNAPSHOT_TURN);
		let turn = LockFile::try_exclusive(&turn_path)?;
		if turn.is_none() || LockFile::is_held(&directory.join(LOCK_NAME))? {
			swept.held_list.push(directory);
			continue;
		}
		swept.add(removed(&directory.join(SNAPSHOT_INDEX))?);
		swept.add(removed(&directory)?);
		drop(turn);
		let _: bool = LockFile::remove_if_free(&turn_path)?;
	}
	drop_if_empty(folder);
	Ok(())
}

fn sweep_temporary(folder: &Path, age: Age, swept: &mut Swept) -> io::Result<()> {
	for path in entry_list(folder).iter().map(DirEntry::path) {
		let is_old = is_older(&path, age.temporary_limit);
		if path.is_file() {
			if is_old {
				let _: bool = LockFile::remove_if_free(&path)?;
			}
			continue;
		}
		let lock = path.join(LOCK_NAME);
		let is_locked = lock.try_exists()?;
		if is_locked && LockFile::is_held(&lock)? {
			swept.held_list.push(path);
			continue;
		}
		if is_locked || is_old {
			swept.add(removed(&path)?);
		}
	}
	if is_older(folder, age.temporary_limit) {
		drop_if_empty(folder);
	}
	Ok(())
}
