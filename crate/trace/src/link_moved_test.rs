use std::fs;
use std::path::PathBuf;
use std::slice;
use std::time::Duration;

use tree::Stamp;

use crate::file_system::FileSystem;
use crate::test_support::Sandbox;
use crate::{Access, FirstListing, NameTable, StampTable, UsedPath};

struct Known {
	own: Stamp,
	path: PathBuf,
	table: StampTable,
}

impl Known {
	fn is_moved(&self, first_seen: Option<Stamp>) -> bool {
		self.is_moved_after(Access::Read, first_seen)
	}

	fn is_moved_after(&self, access: Access, first_seen: Option<Stamp>) -> bool {
		let used = UsedPath {
			access,
			first_listing: None,
			first_own: None,
			first_seen,
			path: self.path.clone(),
		};
		!self.table.moved_list(slice::from_ref(&used), 1).is_empty()
	}

	fn of_link(sandbox: &Sandbox, name: &str) -> Self {
		let path = sandbox.path(name);
		let metadata = fs::symlink_metadata(&path).unwrap();
		let later = metadata
			.modified()
			.unwrap()
			.checked_add(Duration::from_hours(1))
			.unwrap();
		let own = Stamp::of(&metadata);
		let mut table =
			StampTable::open_with(sandbox.path("../none"), later, |_| FileSystem::OnDisk);
		table.know([(path.clone(), own)]);
		Self { own, path, table }
	}
}

fn first_use(sandbox: &Sandbox, name: &str, access: Access) -> UsedPath {
	let path = sandbox.path(name);
	UsedPath {
		access,
		first_listing: NameTable::of(&path).ok().map(|table| FirstListing {
			table,
			..FirstListing::default()
		}),
		first_own: fs::symlink_metadata(&path)
			.ok()
			.map(|metadata| Stamp::of(&metadata)),
		first_seen: followed(sandbox, name),
		path,
	}
}

fn followed(sandbox: &Sandbox, name: &str) -> Option<Stamp> {
	fs::metadata(sandbox.path(name))
		.ok()
		.map(|metadata| Stamp::of(&metadata))
}

#[test]
fn stamp_of_a_link_tells_nothing_about_the_file_behind_it() {
	let sandbox = Sandbox::new();
	sandbox.write("../target_file", "1");
	sandbox.link("../target_file", "a");
	let known = Known::of_link(&sandbox, "a");
	let first = followed(&sandbox, "a");
	assert!(!known.is_moved(first));
	assert!(known.is_moved(None));
	assert!(known.is_moved(Some(known.own)));
	sandbox.write("../target_file", "22");
	for first_seen in [first, None, Some(known.own)] {
		assert!(known.is_moved(first_seen), "{first_seen:?}");
	}
}

#[test]
fn link_turned_to_another_name_of_the_same_file_or_folder_moved() {
	let sandbox = Sandbox::new();
	sandbox.write("one/file", "1");
	sandbox.link("one", "way");
	for (target, other) in [("one/file", "way/file"), ("one", "way")] {
		sandbox.link(target, "a");
		let known = Known::of_link(&sandbox, "a");
		let first = followed(&sandbox, "a");
		assert!(!known.is_moved(first));
		sandbox.link(other, "a");
		assert_eq!(followed(&sandbox, "a"), first);
		assert!(known.is_moved(first), "{target}");
	}
}

#[test]
fn link_to_a_folder_that_became_another_folder_moved() {
	let sandbox = Sandbox::new();
	sandbox.folder("one");
	sandbox.folder("two");
	sandbox.link("one", "a");
	let first = followed(&sandbox, "a");
	let known = Known {
		table: StampTable::default(),
		..Known::of_link(&sandbox, "a")
	};
	sandbox.write("one/new", "");
	assert!(!known.is_moved(first));
	sandbox.link("two", "a");
	assert!(known.is_moved(first));
}

#[test]
fn link_to_nothing_is_known_by_its_own_stamp() {
	let sandbox = Sandbox::new();
	sandbox.link("nothing", "a");
	let known = Known::of_link(&sandbox, "a");
	assert!(!known.is_moved(Some(known.own)));
	assert!(known.is_moved(None));
	sandbox.write("nothing", "");
	assert!(known.is_moved(Some(known.own)));
}

#[test]
fn folder_exchanged_while_it_was_used_and_brought_back_moved() {
	let sandbox = Sandbox::new();
	sandbox.write("source/a", "1");
	sandbox.write("other/a", "2");
	let known = Known::of_link(&sandbox, "source/a");
	assert!(!known.is_moved(None));
	assert!(known.is_moved(followed(&sandbox, "other/a")));
}

#[test]
fn link_that_took_the_place_of_nothing_moved_wherever_it_leads() {
	for target in ["nothing", "a"] {
		let sandbox = Sandbox::new();
		sandbox.link(target, "a");
		let known = Known::of_link(&sandbox, "a");
		assert!(known.is_moved_after(Access::Absent, None), "{target}");
	}
}

#[test]
fn link_to_nothing_that_became_a_loop_moved() {
	let sandbox = Sandbox::new();
	sandbox.link("b", "a");
	let known = Known::of_link(&sandbox, "a");
	let own = Some(known.own);
	assert!(!known.is_moved_after(Access::Absent, own));
	sandbox.link("a", "b");
	assert!(known.is_moved_after(Access::Absent, own));
}

fn is_told_as_moved(sandbox: &Sandbox, used: UsedPath) -> bool {
	let unmoved_behind = UsedPath {
		first_seen: followed(sandbox, "a"),
		..used
	};
	!StampTable::default()
		.moved_list(&[unmoved_behind], 1)
		.is_empty()
}

fn with_something_at(name: &str, access: Access) -> Sandbox {
	let sandbox = Sandbox::new();
	if access == Access::Read {
		sandbox.write(name, "1");
	} else {
		sandbox.folder(name);
	}
	sandbox
}

#[test]
fn name_that_became_a_link_to_what_it_was_moved() {
	for access in [Access::List, Access::Read, Access::Stat] {
		let sandbox = with_something_at("a", access);
		let used = first_use(&sandbox, "a", access);
		assert!(!is_told_as_moved(&sandbox, used.clone()), "{access:?}");
		fs::rename(sandbox.path("a"), sandbox.path("b")).unwrap();
		sandbox.link("b", "a");
		assert!(is_told_as_moved(&sandbox, used), "{access:?}");
	}
}

#[test]
fn link_whose_target_took_its_name_moved() {
	for access in [Access::List, Access::Read, Access::Stat] {
		let sandbox = with_something_at("b", access);
		sandbox.link("b", "a");
		let used = first_use(&sandbox, "a", access);
		assert!(!is_told_as_moved(&sandbox, used.clone()), "{access:?}");
		sandbox.remove("a");
		fs::rename(sandbox.path("b"), sandbox.path("a")).unwrap();
		assert!(is_told_as_moved(&sandbox, used), "{access:?}");
	}
}

#[test]
fn link_to_nothing_that_was_removed_moved() {
	let sandbox = Sandbox::new();
	sandbox.link("nothing", "a");
	let known = Known::of_link(&sandbox, "a");
	let own = Some(known.own);
	assert!(!known.is_moved_after(Access::Absent, own));
	sandbox.remove("a");
	assert!(known.is_moved_after(Access::Absent, own));
	assert!(!known.is_moved_after(Access::Absent, None));
}
