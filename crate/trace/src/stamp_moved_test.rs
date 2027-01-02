use std::fs::{self, File};
use std::path::PathBuf;
use std::slice;
use std::time::{Duration, SystemTime};

use rustix::fs::{CWD, FileType, Mode, mknodat};
use tree::Stamp;

use crate::file_system::FileSystem;
use crate::test_support::Sandbox;
use crate::{Access, FirstListing, NameTable, StampTable, UsedPath};

fn an_hour_later(sandbox: &Sandbox, name: &str) -> SystemTime {
	let made = fs::symlink_metadata(sandbox.path(name)).unwrap();
	made.modified()
		.unwrap()
		.checked_add(Duration::from_hours(1))
		.unwrap()
}

fn known_table(sandbox: &Sandbox, name: &str) -> StampTable {
	let path = sandbox.path(name);
	let metadata = fs::metadata(&path).unwrap();
	let later = metadata
		.modified()
		.unwrap()
		.checked_add(Duration::from_hours(24 * 365 * 100))
		.unwrap();
	let file = sandbox.path("../table");
	let table = on_disk(file.clone(), later);
	drop(table.content(&path, &metadata).unwrap());
	table.keep().unwrap();
	on_disk(file, later)
}

fn on_disk(file: PathBuf, now: SystemTime) -> StampTable {
	StampTable::open_with(file, now, |_| FileSystem::OnDisk)
}

fn stamp(sandbox: &Sandbox, name: &str) -> Option<Stamp> {
	fs::symlink_metadata(sandbox.path(name))
		.ok()
		.map(|metadata| Stamp::of(&metadata))
}

fn used(sandbox: &Sandbox, name: &str, access: Access) -> UsedPath {
	UsedPath {
		access,
		first_listing: NameTable::of(&sandbox.path(name))
			.ok()
			.map(|table| FirstListing {
				table,
				..FirstListing::default()
			}),
		first_own: None,
		first_seen: stamp(sandbox, name),
		path: sandbox.path(name),
	}
}

fn is_moved(table: &StampTable, one: &UsedPath) -> bool {
	let moved_list = table.moved_list(slice::from_ref(one), 1);
	assert!(moved_list.is_empty() || moved_list == [one.path.clone()]);
	!moved_list.is_empty()
}

#[test]
fn file_with_the_stamp_of_its_first_use_did_not_move() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let table = StampTable::default();
	for access in [Access::Read, Access::Stat] {
		let one = used(&sandbox, "a", access);
		assert!(!is_moved(&table, &one));
		sandbox.write("a", "2");
		sandbox.write("a", "1");
		sandbox.age("a", 7);
		assert!(is_moved(&table, &one));
	}
	let unseen = UsedPath {
		first_seen: None,
		..used(&sandbox, "a", Access::Read)
	};
	assert!(is_moved(&table, &unseen));
	let gone = used(&sandbox, "a", Access::Read);
	sandbox.remove("a");
	assert!(is_moved(&table, &gone));
}

#[test]
fn folder_moved_in_with_old_files_is_seen() {
	let sandbox = Sandbox::new();
	for folder in ["source", "other"] {
		sandbox.write(&format!("{folder}/a"), "1");
		sandbox.age(&format!("{folder}/a"), 7);
	}
	let one = used(&sandbox, "source/a", Access::Read);
	fs::rename(sandbox.path("source"), sandbox.path("away")).unwrap();
	fs::rename(sandbox.path("other"), sandbox.path("source")).unwrap();
	assert!(is_moved(&StampTable::default(), &one));
}

#[test]
fn stamp_known_before_the_run_needs_no_first_use() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let unseen = UsedPath {
		first_seen: None,
		..used(&sandbox, "a", Access::Read)
	};
	let table = known_table(&sandbox, "a");
	assert!(!is_moved(&table, &unseen));

	let mut told = on_disk(sandbox.path("../none"), an_hour_later(&sandbox, "a"));
	assert!(is_moved(&told, &unseen));
	told.know([(sandbox.path("a"), stamp(&sandbox, "a").unwrap())]);
	assert!(!is_moved(&told, &unseen));
	sandbox.write("a", "2");
	assert!(is_moved(&table, &unseen));
	assert!(is_moved(&told, &unseen));
}

#[test]
fn stamp_that_was_young_or_of_an_unknown_file_system_is_not_known() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let now = fs::metadata(sandbox.path("a")).unwrap().modified().unwrap();
	let unseen = UsedPath {
		first_seen: None,
		..used(&sandbox, "a", Access::Read)
	};
	let later = an_hour_later(&sandbox, "a");
	let unknown = StampTable::open_with(sandbox.path("../none"), later, |_| FileSystem::Unknown);
	let young = on_disk(sandbox.path("../none"), now);
	for mut table in [young, unknown] {
		table.know([(sandbox.path("a"), stamp(&sandbox, "a").unwrap())]);
		assert!(is_moved(&table, &unseen));
	}
}

#[test]
fn second_hard_link_is_no_move_when_the_content_is_known() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let one = used(&sandbox, "a", Access::Read);
	let table = known_table(&sandbox, "a");
	fs::hard_link(sandbox.path("a"), sandbox.path("b")).unwrap();
	while stamp(&sandbox, "a") == one.first_seen {
		sandbox.mode("a", 0o600);
		sandbox.mode("a", 0o644);
	}
	assert!(!is_moved(&table, &one));
	assert!(is_moved(&StampTable::default(), &one));

	let modified = fs::metadata(sandbox.path("a")).unwrap().modified().unwrap();
	sandbox.write("a", "2");
	File::options()
		.write(true)
		.open(sandbox.path("a"))
		.unwrap()
		.set_modified(modified)
		.unwrap();
	assert!(is_moved(&table, &one));
}

#[test]
fn folder_moved_only_when_it_was_listed_or_is_no_folder() {
	let sandbox = Sandbox::new();
	sandbox.folder("a");
	let looked = used(&sandbox, "a", Access::Stat);
	let listed = used(&sandbox, "a", Access::List);
	let table = StampTable::default();
	assert!(!is_moved(&table, &listed));
	sandbox.write("a/new", "");
	assert!(!is_moved(&table, &looked));
	assert!(is_moved(&table, &listed));
	sandbox.remove("a/new");
	assert_ne!(stamp(&sandbox, "a"), listed.first_seen);
	assert!(!is_moved(&table, &listed));
	fs::remove_dir_all(sandbox.path("a")).unwrap();
	assert!(is_moved(&table, &looked));
	sandbox.write("a", "");
	assert!(is_moved(&table, &looked));

	let file = used(&sandbox, "a", Access::Stat);
	sandbox.remove("a");
	sandbox.folder("a");
	assert!(is_moved(&table, &file));
}

#[test]
fn absent_name_moved_when_it_is_there() {
	let sandbox = Sandbox::new();
	sandbox.link("nothing", "link");
	let table = StampTable::default();
	let absent = |name: &str| UsedPath {
		access: Access::Absent,
		first_listing: None,
		first_own: None,
		first_seen: None,
		path: sandbox.path(name),
	};
	assert!(!is_moved(&table, &absent("none")));
	let link = UsedPath {
		first_seen: stamp(&sandbox, "link"),
		..absent("link")
	};
	assert!(!is_moved(&table, &link));
	assert!(is_moved(&table, &absent("link")));
	sandbox.write("nothing", "");
	assert!(is_moved(&table, &link));
	assert!(is_moved(&table, &absent("nothing")));
}

#[test]
fn many_paths_are_asked_by_many_threads_in_their_order() {
	let sandbox = Sandbox::new();
	let used_list: Vec<UsedPath> = (0..200_u32)
		.map(|number| {
			let name = format!("{number:03}");
			sandbox.write(&name, "");
			used(&sandbox, &name, Access::Read)
		})
		.collect();
	for name in ["150", "007"] {
		sandbox.write(name, "changed");
	}
	let moved: [PathBuf; 2] = ["007", "150"].map(|name| sandbox.path(name));
	assert_eq!(StampTable::default().moved_list(&used_list, 8), moved);
}

#[test]
fn known_content_that_went_and_came_back_is_a_move() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let table = known_table(&sandbox, "a");
	let one = used(&sandbox, "a", Access::Read);
	sandbox.write("a", "2");
	sandbox.write("a", "1");
	sandbox.age("a", 7);
	assert!(is_moved(&table, &one));
}

#[test]
fn pipe_that_was_used_moved_only_when_something_else_lies_there() {
	let sandbox = Sandbox::new();
	sandbox.write("other", "1");
	mknodat(CWD, sandbox.path("pipe"), FileType::Fifo, Mode::RWXU, 0).unwrap();
	let table = StampTable::default();
	let one = used(&sandbox, "pipe", Access::Read);
	sandbox.mode("pipe", 0o600);
	assert!(!is_moved(&table, &one));
	fs::rename(sandbox.path("other"), sandbox.path("pipe")).unwrap();
	assert!(is_moved(&table, &one));
}
