use std::fs;
use std::path::{Path, PathBuf};

use trace::{Access, Judged, JudgedKind};
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};
use workspace::Target;

use crate::judged_disk::JudgedDisk;
use crate::recorded_test::{LATER, bench, keep, trace_of};
use crate::test_support::outcome::outcome_list;

const fn entry(kind: EntryKind, id: ObjectId) -> Entry {
	Entry { id, kind }
}

fn tree(entry_list: &[(&str, EntryKind, &str)]) -> Tree {
	Tree::from_entry_list(
		entry_list
			.iter()
			.map(|(path, kind, text)| {
				let id = ObjectId::of_blob(ObjectFormat::Sha1, text.as_bytes());
				(PathBuf::from(path), entry(*kind, id))
			})
			.collect(),
	)
}

#[test]
fn record_of_the_worktree_holds_for_the_index_with_the_same_content() {
	let mut bench = bench();
	bench.disk.write("d/one", "1");
	bench.pass();
	let used_list = [
		("a.txt", Access::Read),
		("d", Access::List),
		("none", Access::Absent),
	];
	let trace = trace_of(&bench, &used_list);
	drop(keep(&bench, &trace, LATER));
	bench.target = Target::Index(None);
	let same = bench.workspace();
	let outcome = |workspace| outcome_list(&bench.plan_of(workspace).unwrap())[0].clone();

	assert_eq!(outcome(&same), "a passed 1");
	bench.disk.write("a.txt", "2");
	bench.disk.write("d/new", "1");
	bench.disk.write("none", "1");
	assert_eq!(outcome(&same), "a passed 1");

	let other = bench.workspace();
	bench.disk.write("a.txt", "a");
	for name in ["d/new", "none"] {
		fs::remove_file(bench.disk.path(name)).unwrap();
	}
	assert!(outcome(&other).starts_with("a run "));
}

#[test]
fn file_the_index_lacks_or_changes_is_no_input_of_the_record() {
	for (name, text) in [("new", "1"), ("a.txt", "2")] {
		let mut bench = bench();
		bench.target = Target::Index(None);
		let staged = bench.workspace();
		bench.target = Target::Worktree;
		bench.disk.write(name, text);
		bench.pass();
		let trace = trace_of(&bench, &[(name, Access::Read)]);
		drop(keep(&bench, &trace, LATER));
		assert_eq!(bench.outcome(), ["a passed 1"]);
		assert!(
			outcome_list(&bench.plan_of(&staged).unwrap())[0].starts_with("a run "),
			"{name}"
		);
	}
}

fn disk_tree() -> Tree {
	tree(&[
		("a", EntryKind::File, "2"),
		("d/e/f", EntryKind::File, "1"),
		("link", EntryKind::Symlink, "a"),
		("moved", EntryKind::Symlink, "b"),
		("new/a", EntryKind::File, "1"),
		("sub", EntryKind::Submodule, "1"),
	])
}

fn judged_tree() -> Tree {
	tree(&[
		("a", EntryKind::File, "1"),
		("d/e/f", EntryKind::File, "1"),
		("d/l", EntryKind::Symlink, "f"),
		("d/x", EntryKind::Executable, "1"),
		("link", EntryKind::Symlink, "a"),
		("moved", EntryKind::Symlink, "a"),
		("sub", EntryKind::Submodule, "1"),
	])
}

#[test]
fn place_of_each_name_is_told_by_the_judged_tree() {
	let [disk, judged] = [disk_tree(), judged_tree()];
	let folder_list = [PathBuf::from(".venv")];
	let known = JudgedDisk {
		disk: &disk,
		folder_list: &folder_list,
		judged: &judged,
	};
	let of = |name: &str, access: Access| known.of(Path::new(name), access);
	for (name, expected) in [
		("link", Judged::AsFound),
		("moved", Judged::Other),
		("sub", Judged::Other),
		("sub/a", Judged::Other),
		("new", Judged::Absent),
		("new/a", Judged::Absent),
		("a/below", Judged::Absent),
		("ignored", Judged::AsFound),
		(".venv/a", Judged::AsFound),
		(".git/info/exclude", Judged::AsFound),
	] {
		assert_eq!(of(name, Access::Stat), expected, "{name}");
	}
	assert_eq!(of("ignored", Access::Absent), Judged::Absent);
	assert_eq!(of(".venv/a", Access::Absent), Judged::AsFound);
	let same = JudgedDisk {
		disk: &judged,
		..known
	};
	assert_eq!(same.of(Path::new("sub/a"), Access::Read), Judged::AsFound);
}

#[test]
fn file_and_folder_are_told_with_what_they_hold() {
	let [disk, judged] = [disk_tree(), judged_tree()];
	let folder_list = [PathBuf::from(".venv")];
	let known = JudgedDisk {
		disk: &disk,
		folder_list: &folder_list,
		judged: &judged,
	};
	let of = |name: &str, access: Access| known.of(Path::new(name), access);
	let Judged::File { id, is_executable } = of("d/x", Access::Read) else {
		panic!("not a file");
	};
	assert!(is_executable, "{id}");
	assert_eq!(
		of("d", Access::List),
		Judged::Folder(vec![
			("e".into(), JudgedKind::Folder),
			("l".into(), JudgedKind::Link),
			("x".into(), JudgedKind::File),
		])
	);
	assert!(matches!(of("", Access::List), Judged::Folder(list) if list.len() == 5));
}
