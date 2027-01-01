use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustix::fs::{AtFlags, CWD, StatxFlags, statx};
use tempfile::TempDir;

use crate::Stamp;

const CHANGED: &str = "1000,500000000";
const STORED: &str =
	r#"{"changed":[1000,500000000],"device":1,"inode":2,"mode":3,"modified":[4,5],"size":6}"#;

fn changed_at(time: &str) -> Stamp {
	stamp(&STORED.replace(CHANGED, time))
}

fn moment(millisecond: u64) -> SystemTime {
	UNIX_EPOCH
		.checked_add(Duration::from_millis(millisecond))
		.unwrap()
}

fn stamp(text: &str) -> Stamp {
	serde_json::from_str(text).unwrap()
}

#[test]
fn every_number_counts_and_the_change_time_can_be_left_out() {
	let known = stamp(STORED);
	assert_eq!(known, stamp(STORED));
	assert_eq!(serde_json::to_string(&known).unwrap(), STORED);
	for (old, new, is_change_time) in [
		("[1000,", "[1001,", true),
		("500000000]", "500000001]", true),
		(r#""device":1"#, r#""device":9"#, false),
		(r#""inode":2"#, r#""inode":9"#, false),
		(r#""mode":3"#, r#""mode":9"#, false),
		("[4,", "[9,", false),
		(",5]", ",9]", false),
		(r#""size":6"#, r#""size":9"#, false),
	] {
		let other = stamp(&STORED.replace(old, new));
		assert_ne!(known, other, "{new}");
		assert_eq!(
			known.is_same_but_for_change_time(&other),
			is_change_time,
			"{new}"
		);
	}
}

#[test]
fn stamp_of_a_system_call_is_the_stamp_of_the_metadata() {
	let place = TempDir::new().unwrap();
	let path = place.path().join("file");
	fs::write(&path, "text").unwrap();
	let found = statx(CWD, &path, AtFlags::empty(), StatxFlags::BASIC_STATS).unwrap();
	let known = Stamp::of(&fs::symlink_metadata(&path).unwrap());
	assert_eq!(Stamp::of_statx(&found), known);
	assert!(known.is_same_file(&known));
	let folder = Stamp::of(&fs::symlink_metadata(place.path()).unwrap());
	assert!(!known.is_same_file(&folder));
}

#[test]
fn stamp_is_old_100_milliseconds_after_its_change() {
	let known = stamp(STORED);
	assert!(!known.is_old_at(moment(1_000_500)));
	assert!(!known.is_old_at(moment(1_000_599)));
	assert!(known.is_old_at(moment(1_000_600)));
	assert!(known.is_old_at(moment(9_000_000)));
}

#[test]
fn stamp_in_whole_seconds_is_old_after_2_seconds() {
	let whole = changed_at("1000,0");
	for young in [1_000_100, 1_000_999, 1_001_100, 1_001_999] {
		assert!(!whole.is_old_at(moment(young)), "{young}");
	}
	assert!(whole.is_old_at(moment(1_002_000)));
	assert!(changed_at("1000,1").is_old_at(moment(1_000_101)));
}

#[test]
fn stamp_from_the_future_or_without_a_real_time_is_never_old() {
	let known = stamp(STORED);
	assert!(!known.is_old_at(moment(0)));
	assert!(!known.is_old_at(moment(1_000_000)));
	for time in ["9223372036854775807,0", "1,-1"] {
		assert!(!changed_at(time).is_old_at(moment(9_000_000)), "{time}");
	}
	assert!(changed_at("-5,0").is_old_at(moment(0)));
}

#[test]
fn file_replaced_by_one_of_the_same_size_and_time_has_another_stamp() {
	let place = TempDir::new().unwrap();
	let path = |name: &str| place.path().join(name);
	let stamp_of = |name: &str| Stamp::of(&fs::symlink_metadata(path(name)).unwrap());
	for (name, content) in [("file", "1"), ("other", "2")] {
		fs::write(path(name), content).unwrap();
		File::options()
			.write(true)
			.open(path(name))
			.unwrap()
			.set_modified(UNIX_EPOCH)
			.unwrap();
	}
	let known = stamp_of("file");
	assert_eq!(known, stamp_of("file"));
	fs::rename(path("other"), path("file")).unwrap();
	let replaced = stamp_of("file");
	assert_ne!(known, replaced);
	assert!(!known.is_same_but_for_change_time(&replaced));
	fs::set_permissions(path("file"), Permissions::from_mode(0o700)).unwrap();
	assert!(!replaced.is_same_but_for_change_time(&stamp_of("file")));
}

#[test]
fn numbers_of_a_stamp_give_the_same_stamp_again() {
	for time in [CHANGED, "-5,0", "9223372036854775807,1"] {
		let known = changed_at(time);
		assert_eq!(Stamp::of_number_list(known.number_list()), Some(known));
	}
	assert_eq!(stamp(STORED).device(), 1);
	assert_eq!(stamp(STORED).mode(), 3);
	assert_eq!(Stamp::of_number_list([u64::MAX; 8]), None);
}
