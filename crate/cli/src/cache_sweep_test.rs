use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cli_core::lockfile::LockFile;
use jiff::Timestamp;
use tempfile::TempDir;
use workspace::CacheFolder;

use crate::cache_sweep::{Swept, sweep, sweep_apart};

const DAY: Duration = Duration::from_hours(24);
const FAR: i64 = 4_000_000_000;
const NOTHING: Duration = Duration::ZERO;

struct Cache {
	_root: TempDir,
	folder: CacheFolder,
	repository: PathBuf,
}

impl Cache {
	fn holds(&self, name: &str) -> bool {
		self.repository.join(name).exists()
	}

	fn new(file_list: &[&str]) -> Self {
		let root = tempfile::tempdir().expect("no temporary folder");
		let folder = CacheFolder::new(root.path().join("cache"));
		let repository = folder.repository(Path::new("/repository/.git")).path;
		for name in file_list {
			let path = repository.join(name);
			fs::create_dir_all(path.parent().expect("no parent")).expect("no folder");
			fs::write(path, "12345").expect("no file");
		}
		Self {
			_root: root,
			folder,
			repository,
		}
	}

	fn swept(&self, unused_for: Duration) -> Swept {
		let now = Timestamp::from_second(FAR).expect("no such time");
		sweep(&self.folder, now, unused_for).expect("not swept")
	}
}

#[test]
fn everything_unused_is_removed_with_its_folder() {
	let cache = Cache::new(&[
		"snapshot/0/tree/a",
		"shell/key.json",
		"shell/key.lock",
		"temporary/x/lock",
		"temporary/y/scratch/a",
		"temporary/creation.lock",
		"lane/clippy.lock",
		"listing/ab",
		"selection/ab",
		"tree/ab",
		"target/lint",
		"profile/ab/note",
		"place",
	]);
	fs::remove_dir_all(cache.repository.join("profile")).expect("no folder");
	let swept = cache.swept(NOTHING);
	assert_eq!(swept.held_list, Vec::<PathBuf>::new());
	assert!(swept.byte_count >= 25, "{swept:?}");
	assert!(!cache.repository.exists());
}

#[test]
fn what_was_used_lately_stays() {
	let cache = Cache::new(&["snapshot/0/tree/a", "shell/key.json", "target/lint"]);
	let century = Duration::from_hours(24 * 365 * 200);
	assert_eq!(cache.swept(century), Swept::default());
	for name in ["snapshot/0/tree/a", "shell/key.json", "target/lint"] {
		assert!(cache.holds(name), "{name}");
	}
}

#[test]
fn a_private_folder_that_a_run_holds_stays() {
	let cache = Cache::new(&["temporary/run/lock", "temporary/run/1/home/a"]);
	let lock = LockFile::exclusive(&cache.repository.join("temporary/run/lock")).expect("no lock");
	let swept = cache.swept(DAY);
	assert_eq!(swept.held_list, [cache.repository.join("temporary/run")]);
	assert!(cache.holds("temporary/run/1/home/a"));
	drop(lock);
	assert_eq!(cache.swept(DAY).held_list, Vec::<PathBuf>::new());
	assert!(!cache.holds("temporary/run"));
}

#[test]
fn a_snapshot_that_a_run_holds_stays() {
	let cache = Cache::new(&["snapshot/0/tree/a", "snapshot/0/lock"]);
	let lock = LockFile::exclusive(&cache.repository.join("snapshot/0/lock")).expect("no lock");
	let swept = cache.swept(NOTHING);
	assert_eq!(swept.held_list, [cache.repository.join("snapshot/0")]);
	assert!(cache.holds("snapshot/0/tree/a"));
	drop(lock);
}

#[test]
fn a_dev_shell_being_built_stays() {
	let cache = Cache::new(&["shell/key.json", "shell/key.lock"]);
	let lock = LockFile::exclusive(&cache.repository.join("shell/key.lock")).expect("no lock");
	let swept = cache.swept(NOTHING);
	assert_eq!(swept.held_list, [cache.repository.join("shell")]);
	assert!(cache.holds("shell/key.json"));
	drop(lock);
}

#[test]
fn a_cache_that_was_never_used_is_empty() {
	assert_eq!(Cache::new(&[]).swept(NOTHING), Swept::default());
}

#[test]
fn copies_kept_apart_follow_the_same_age_and_lock() {
	let root = tempfile::tempdir().expect("no temporary folder");
	let apart = root.path().join("apart");
	for name in ["one/0/tree/a", "two/0/tree/a", "two/0/lock"] {
		let path = apart.join(name);
		fs::create_dir_all(path.parent().expect("no parent")).expect("no folder");
		fs::write(path, "12345").expect("no file");
	}
	let swept = |now: i64, unused_for: Duration| {
		let mut swept = Swept::default();
		let at = Timestamp::from_second(now).expect("no such time");
		sweep_apart(&apart, at, unused_for, &mut swept).expect("not swept");
		swept
	};
	assert_eq!(swept(FAR, DAY * 36_500), Swept::default());
	let lock = LockFile::exclusive(&apart.join("two/0/lock")).expect("no lock");
	let held = swept(FAR, DAY);
	assert_eq!(held.held_list, [apart.join("two/0")]);
	assert!(held.byte_count >= 5, "{held:?}");
	assert!(!apart.join("one").exists());
	drop(lock);
	assert_eq!(swept(FAR, NOTHING).held_list, Vec::<PathBuf>::new());
	assert!(!apart.exists());
}
