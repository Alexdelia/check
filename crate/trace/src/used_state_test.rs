use std::fs::{self, File};
use std::path::{Path, PathBuf};

use crate::test_support::Sandbox;
use crate::{Access, RecordedInput, Role};

const LARGE: u64 = 100 << 20_u32;

#[test]
fn looked_at_file_outside_holds_with_a_new_time_and_not_with_other_content() {
	let sandbox = Sandbox::new();
	sandbox.write("../out", "one");
	sandbox.age("../out", 7);
	let path = sandbox.outside("out");
	for access in [Access::Read, Access::Stat] {
		let recorded = sandbox.record(&[(&path, access)]);
		sandbox.age("../out", 9);
		assert_eq!(sandbox.difference(&recorded), None);
		sandbox.write("../other", "two");
		sandbox.age("../other", 7);
		fs::rename(sandbox.outside("other"), &path).unwrap();
		assert_eq!(sandbox.difference(&recorded).as_ref(), Some(&path));
		sandbox.write("../out", "one");
		assert_eq!(sandbox.difference(&recorded), None);
	}
}

#[test]
fn size_of_a_looked_at_file_makes_no_exception() {
	let sandbox = Sandbox::new();
	sandbox.write("../large", "a");
	let path = sandbox.outside("large");
	let file = File::options().write(true).open(&path).unwrap();
	file.set_len(LARGE).unwrap();
	sandbox.age("../large", 7);
	let recorded = sandbox.record(&[(&path, Access::Stat)]);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("../large", "b");
	file.set_len(LARGE).unwrap();
	sandbox.age("../large", 7);
	assert_eq!(sandbox.difference(&recorded), Some(path));
}

#[test]
fn each_execute_bit_counts_outside_of_the_tree_and_the_one_of_git_in_it() {
	let sandbox = Sandbox::new();
	for (name, own_bit_alone_counts) in [("../out", false), ("in", true)] {
		sandbox.write(name, "1");
		sandbox.mode(name, 0o755);
		let recorded = sandbox.record(&[(name, Access::Stat)]);
		sandbox.mode(name, 0o655);
		assert!(sandbox.difference(&recorded).is_some(), "{name}");
		sandbox.mode(name, 0o744);
		assert_eq!(
			sandbox.difference(&recorded).is_none(),
			own_bit_alone_counts,
			"{name}"
		);
		sandbox.mode(name, 0o755);
		assert_eq!(sandbox.difference(&recorded), None);
	}
}

#[test]
fn looked_at_folder_outside_is_a_folder_and_no_time() {
	let sandbox = Sandbox::new();
	sandbox.folder("../shared");
	let path = sandbox.outside("shared");
	let recorded = sandbox.record(&[(&path, Access::Stat)]);
	sandbox.write("../shared/counter", "1");
	assert_eq!(sandbox.difference(&recorded), None);
	fs::remove_dir_all(&path).unwrap();
	assert_eq!(sandbox.difference(&recorded).as_ref(), Some(&path));
	sandbox.write("../shared", "");
	assert_eq!(sandbox.difference(&recorded).as_ref(), Some(&path));
}

#[test]
fn listing_tells_the_names_the_project_knows_from_the_others() {
	let mut sandbox = Sandbox::new();
	sandbox.write("a/known", "");
	sandbox.write("a/secret", "");
	sandbox.set_role("a/secret", Role::Environment(PathBuf::from("a/secret")));
	let state = |recorded: &RecordedInput| {
		let text = serde_json::to_string(recorded).unwrap();
		let hash_of = |name: &str| {
			let end = text.split(name).nth(1).unwrap();
			end.get(3..35).unwrap().to_owned()
		};
		(hash_of("known"), hash_of("whole"))
	};
	let recorded = sandbox.record(&[("a", Access::List)]);
	let before = state(&recorded);
	assert_ne!(before.0, before.1);
	sandbox.remove("a/secret");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
	let after = state(&sandbox.record(&[("a", Access::List)]));
	assert_eq!(before.0, after.0);
	assert_eq!(after.0, after.1);
}

#[test]
fn name_that_only_becomes_known_is_the_same_listing() {
	let mut sandbox = Sandbox::new();
	sandbox.folder("a/empty");
	sandbox.set_role("a/empty", Role::Environment(PathBuf::from("a/empty")));
	let recorded = sandbox.record(&[("a", Access::List)]);
	sandbox.set_role(
		"a/empty",
		Role::Tree {
			id: None,
			path: PathBuf::from("a/empty"),
		},
	);
	assert_eq!(sandbox.difference(&recorded), None);
}

#[test]
fn link_on_the_way_is_its_target() {
	let sandbox = Sandbox::new();
	sandbox.write("../one/a", "same");
	sandbox.write("../two/a", "same");
	sandbox.link(&sandbox.outside("one"), "../way");
	let used = sandbox.outside("way/a");
	let recorded = sandbox.record(&[(&used, Access::Read)]);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.link(&sandbox.outside("two"), "../way");
	assert_eq!(sandbox.difference(&recorded), Some(sandbox.outside("way")));
}

#[test]
fn absent_name_outside_holds_until_it_is_there() {
	let sandbox = Sandbox::new();
	let path = sandbox.outside("none");
	let recorded = sandbox.record(&[(&path, Access::Absent)]);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("../none", "");
	assert_eq!(sandbox.difference(&recorded), Some(path));
}

#[test]
fn port_that_refused_must_refuse_again() {
	let mut sandbox = Sandbox::new();
	sandbox.refuse(&["127.0.0.1:5432"]);
	let recorded = sandbox.record(&[]).with_refused(["127.0.0.1:5432".into()]);
	let text = serde_json::to_string(&recorded).unwrap();
	assert_eq!(
		serde_json::from_str::<RecordedInput>(&text).unwrap(),
		recorded
	);
	assert_eq!(sandbox.difference(&recorded), None);
	assert!(!recorded.touches(Path::new("127.0.0.1:5432")));
	sandbox.refuse(&[]);
	assert_eq!(
		sandbox.difference(&recorded).as_deref(),
		Some("127.0.0.1:5432")
	);
}

#[test]
fn link_to_nothing_where_nothing_was_is_something_new() {
	let sandbox = Sandbox::new();
	let recorded = sandbox.record(&[("name", Access::Absent)]);
	sandbox.link("nothing", "name");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("name"));
	sandbox.remove("name");
	assert_eq!(sandbox.difference(&recorded), None);
}

#[test]
fn link_on_the_way_is_not_the_content_behind_it() {
	let sandbox = Sandbox::new();
	sandbox.write("file", "1");
	sandbox.link("file", "way");
	let recorded = sandbox.record(&[("way/none", Access::Absent)]);
	sandbox.write("file", "2");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.link("other", "way");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("way"));
	sandbox.remove("way");
	sandbox.write("way", "1");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("way"));
}

#[test]
fn unreadable_file_that_was_looked_at_counts_by_its_look() {
	let sandbox = Sandbox::new();
	for name in ["in", "../out"] {
		let hidden = |text: &str| {
			sandbox.write(name, text);
			sandbox.mode(name, 0);
		};
		hidden("");
		let recorded = sandbox.record(&[(name, Access::Stat)]);
		assert_eq!(sandbox.difference(&recorded), None);
		sandbox.mode(name, 0o600);
		hidden("22");
		assert!(sandbox.difference(&recorded).is_some(), "{name}");

		let grown = sandbox.record(&[(name, Access::Stat)]);
		sandbox.remove(name);
		sandbox.folder(name);
		sandbox.mode(name, 0);
		assert!(sandbox.difference(&grown).is_some(), "{name}");
	}
}

#[test]
fn unreadable_folder_that_was_looked_at_is_a_folder_and_no_time() {
	let sandbox = Sandbox::new();
	sandbox.folder("a");
	sandbox.mode("a", 0);
	let recorded = sandbox.record(&[("a", Access::Stat)]);
	sandbox.mode("a", 0o700);
	sandbox.write("a/new", "");
	sandbox.mode("a", 0);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.mode("a", 0o700);
	fs::remove_dir_all(sandbox.path("a")).unwrap();
	sandbox.write("a", "");
	sandbox.mode("a", 0);
	assert!(sandbox.difference(&recorded).is_some());
}

#[test]
fn unreadable_file_that_was_read_is_never_recorded() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.mode("a", 0);
	let is_readable = fs::read(sandbox.path("a")).is_ok();
	assert_eq!(
		sandbox.try_record(&[("a", Access::Read)], &[]).is_ok(),
		is_readable
	);
}
