use std::fs::{self, File};
use std::os::fd::AsFd as _;
use std::os::unix::fs::symlink;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tempfile::TempDir;
use tree::Stamp;

use crate::file_system::{FileSystem, file_system_at};
use crate::write_back::{NEVER, SHORTEST_DISTANCE};

const CHANGED: u64 = 1_000;

fn after(millisecond: u64) -> SystemTime {
	UNIX_EPOCH
		.checked_add(Duration::from_secs(CHANGED))
		.unwrap()
		.checked_add(Duration::from_millis(millisecond))
		.unwrap()
}

fn stamp(nanosecond: u64) -> Stamp {
	Stamp::of_number_list([CHANGED, nanosecond, 1, 1, 0o100_644, CHANGED, 0, 1]).unwrap()
}

#[test]
fn file_system_is_told_by_its_number() {
	for (number, expected) in [
		(0x0102_1994, FileSystem::InMemory),
		(0xEF53, FileSystem::OnDisk),
		(0x9123_683E, FileSystem::OnDisk),
		(0x6969, FileSystem::Unknown),
		(0x4D44, FileSystem::Unknown),
	] {
		assert_eq!(FileSystem::of_number(number), expected, "{number:x}");
	}
	let process = File::open("/proc/self/stat").unwrap();
	assert_eq!(FileSystem::of(process.as_fd()), FileSystem::Unknown);
}

#[test]
fn each_change_is_told_100_milliseconds_later_and_never_by_an_unknown_file_system() {
	for (nanosecond, age, is_told) in [
		(1_000_000, 100, false),
		(1_000_000, 101, true),
		(0, 101, false),
		(0, 1_099, false),
		(0, 1_100, true),
	] {
		for (file_system, expected) in [
			(FileSystem::InMemory, is_told),
			(FileSystem::OnDisk, is_told),
			(FileSystem::Unknown, false),
		] {
			assert_eq!(
				file_system.tells_each_change(&stamp(nanosecond), after(age)),
				expected,
				"{file_system:?} {nanosecond} {age}"
			);
		}
	}
}

#[test]
fn mapped_write_is_told_only_by_a_disk_and_only_after_it_was_written_back() {
	for (age, is_told) in [
		(500, false),
		(60_000, false),
		(180_100, false),
		(180_101, true),
	] {
		for (file_system, expected) in [
			(FileSystem::InMemory, false),
			(FileSystem::OnDisk, is_told),
			(FileSystem::Unknown, false),
		] {
			assert_eq!(
				file_system.has_written_back(&stamp(1_000_000), after(age), SHORTEST_DISTANCE),
				expected,
				"{file_system:?} {age}"
			);
		}
	}
	let old = stamp(1_000_000);
	let years_later = after(1_000_000_000_000);
	assert!(FileSystem::OnDisk.has_written_back(&old, years_later, SHORTEST_DISTANCE));
	assert!(!FileSystem::OnDisk.has_written_back(&old, years_later, NEVER));
}

#[test]
fn link_lies_on_its_own_file_system_and_leads_to_another() {
	let folder = TempDir::new().unwrap();
	let link = folder.path().join("link");
	symlink("/proc/self/stat", &link).unwrap();
	let own = Stamp::of(&fs::symlink_metadata(&link).unwrap());
	let followed = Stamp::of(&fs::metadata(&link).unwrap());
	let found = |device| file_system_at(&link, device, FileSystem::of);
	let beside = File::open(folder.path()).unwrap();
	assert_eq!(found(own.device()), Some(FileSystem::of(beside.as_fd())));
	assert_eq!(found(followed.device()), Some(FileSystem::Unknown));
	assert_eq!(found(u64::MAX), None);
}
