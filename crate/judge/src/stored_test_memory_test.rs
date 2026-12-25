use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use clock::ManualClock;
use jiff::Timestamp;
use once::{Key, KeyEncoder, Store};
use rust::TestMemory as _;
use tempfile::TempDir;
use verdict::VerdictStore;

use crate::{StoredTestMemory, sweep};

const NOW: Timestamp = Timestamp::constant(1_700_000_000, 0);

fn key(name: &str) -> Key {
	KeyEncoder::new(name, 1).key()
}

fn memory(folder: &Path, now: Timestamp) -> StoredTestMemory {
	let store = Store::open_with_clock(&folder.join("cache"), Arc::new(ManualClock::at(now)));
	StoredTestMemory {
		memory: RefCell::new(
			VerdictStore::new(store.clone())
				.memory(&key("identity"), None)
				.unwrap(),
		),
		now,
		profile: folder.join("profile"),
		store,
	}
}

fn system_time(timestamp: Timestamp) -> SystemTime {
	SystemTime::try_from(timestamp).unwrap()
}

#[test]
fn recorded_binary_is_known_to_the_next_run() {
	let folder = TempDir::new().unwrap();
	memory(folder.path(), NOW).record(&key("a"), None).unwrap();
	let next = memory(folder.path(), NOW);
	assert!(next.passed(&key("a")));
	assert!(!next.passed(&key("b")));
	assert_eq!(next.profile(&key("a")), None);
}

#[test]
fn memo_is_kept_apart_from_the_verdicts() {
	let folder = TempDir::new().unwrap();
	let known = memory(folder.path(), NOW);
	assert_eq!(known.memo(&key("a")), None);
	known.set_memo(&key("a"), b"words").unwrap();
	assert_eq!(known.memo(&key("a")).as_deref(), Some(b"words".as_slice()));
	assert_eq!(known.store.value(&key("a"), NOW).unwrap(), None);
	assert!(!known.passed(&key("a")));
}

#[test]
fn profile_is_copied_and_kept_while_it_is_used() {
	let folder = TempDir::new().unwrap();
	let source = folder.path().join("source");
	fs::write(&source, "counts").unwrap();
	memory(folder.path(), NOW)
		.record(&key("a"), Some(&source))
		.unwrap();
	memory(folder.path(), NOW)
		.record(&key("b"), Some(&source))
		.unwrap();
	fs::remove_file(&source).unwrap();
	let later = NOW.checked_add(Duration::from_hours(1)).unwrap();
	let next = memory(folder.path(), later);
	let used = next.profile(&key("a")).unwrap();
	assert_eq!(fs::read_to_string(&used).unwrap(), "counts");
	let name = key("a").to_string();
	assert_eq!(
		used,
		folder
			.path()
			.join("profile")
			.join(name.get(..2).unwrap())
			.join(format!("{name}.profdata"))
	);
	assert_eq!(
		used.metadata().unwrap().modified().unwrap(),
		system_time(later)
	);
	sweep(&folder.path().join("profile"), system_time(later));
	assert!(next.profile(&key("a")).is_some());
	assert_eq!(next.profile(&key("b")), None);
	assert!(next.passed(&key("b")));
}

#[test]
fn profile_that_cannot_be_kept_leaves_the_binary_unknown() {
	let folder = TempDir::new().unwrap();
	let known = memory(folder.path(), NOW);
	drop(
		known
			.record(&key("a"), Some(&folder.path().join("gone")))
			.unwrap_err(),
	);
	assert!(!known.passed(&key("a")));
}

#[test]
fn sweep_removes_leftovers_and_nothing_foreign() {
	let folder = TempDir::new().unwrap();
	let write = |name: &str| {
		let path = folder.path().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, "").unwrap();
	};
	for name in [
		"ab/x.profdata",
		"ab/.temporary-1",
		"ab/note.txt",
		"other/x.profdata",
	] {
		write(name);
	}
	let far = system_time(Timestamp::constant(100_000_000_000, 0));
	sweep(folder.path(), SystemTime::UNIX_EPOCH);
	assert!(folder.path().join("ab/x.profdata").exists());
	sweep(folder.path(), far);
	assert!(!folder.path().join("ab/x.profdata").exists());
	assert!(!folder.path().join("ab/.temporary-1").exists());
	assert!(folder.path().join("ab/note.txt").exists());
	assert!(folder.path().join("other/x.profdata").exists());
	sweep(&folder.path().join("gone"), far);
}
