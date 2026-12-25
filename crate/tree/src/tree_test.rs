use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use proptest::collection::vec;
use proptest::prelude::ProptestConfig;
use proptest::proptest;

use crate::test_support::{file, tree_of};
use crate::{Entry, EntryKind, ObjectFormat, Tree};

fn difference(present: &Tree, base: &Tree) -> Vec<String> {
	present
		.difference(base)
		.iter()
		.map(|path| path.to_string_lossy().into_owned())
		.collect()
}

#[test]
fn entries_are_sorted_by_path_bytes_and_the_last_duplicate_wins() {
	let tree = tree_of(&[
		("a/b", file("1")),
		("a.txt", file("2")),
		("a", file("old")),
		("a", file("new")),
	]);
	let path_list: Vec<&Path> = tree.iter().map(|located| located.0).collect();
	assert_eq!(
		path_list,
		[Path::new("a"), Path::new("a.txt"), Path::new("a/b")]
	);
	assert_eq!(tree.len(), 3);
	assert_eq!(tree.get(Path::new("a")), Some(&file("new")));
	assert_eq!(tree.get(Path::new("a/c")), None);
	assert!(tree.contains(Path::new("a/b")));
	assert!(!tree.contains(Path::new("b")));
	assert!(!tree.is_empty());
	assert!(Tree::default().is_empty());
}

#[test]
fn difference_holds_added_deleted_and_changed_paths() {
	let executable = Entry {
		kind: EntryKind::Executable,
		..file("same")
	};
	let base = tree_of(&[
		("changed", file("1")),
		("deleted", file("1")),
		("mode", file("same")),
		("same", file("1")),
	]);
	let present = tree_of(&[
		("added", file("1")),
		("changed", file("2")),
		("mode", executable),
		("same", file("1")),
	]);
	assert_eq!(
		difference(&present, &base),
		["added", "changed", "deleted", "mode"]
	);
	assert_eq!(difference(&base, &base), Vec::<String>::new());
}

#[test]
fn content_id_changes_with_path_kind_and_content() {
	let id_of = |path: &str, entry: Entry| {
		tree_of(&[(path, entry)])
			.content_id(ObjectFormat::Sha1)
			.to_string()
	};
	let executable = Entry {
		kind: EntryKind::Executable,
		..file("1")
	};
	let id_set = BTreeSet::from([
		id_of("a", file("1")),
		id_of("a", file("2")),
		id_of("a", executable),
		id_of("b", file("1")),
	]);
	assert_eq!(id_set.len(), 4);
	assert_eq!(id_of("a", file("1")), id_of("a", file("1")));
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(64))]

	#[test]
	fn tree_behaves_like_a_map(
		present in vec(("[a-c/.]{1,3}", "[xy]"), 0..12),
		base in vec(("[a-c/.]{1,3}", "[xy]"), 0..12),
	) {
		let tree_and_map = |list: &[(String, String)]| {
			let entry_list: Vec<(PathBuf, Entry)> = list
				.iter()
				.map(|named| (PathBuf::from(&named.0), file(&named.1)))
				.collect();
			let map: BTreeMap<String, Entry> = list
				.iter()
				.map(|named| (named.0.clone(), file(&named.1)))
				.collect();
			(Tree::from_entry_list(entry_list), map)
		};
		let (present_tree, present_map) = tree_and_map(&present);
		let (base_tree, base_map) = tree_and_map(&base);
		assert_eq!(present_tree.len(), present_map.len());
		for (path, entry) in &present_map {
			assert_eq!(present_tree.get(Path::new(path)), Some(entry));
		}
		let expected: BTreeSet<PathBuf> = present_map
			.keys()
			.chain(base_map.keys())
			.filter(|path| present_map.get(*path) != base_map.get(*path))
			.map(PathBuf::from)
			.collect();
		assert_eq!(present_tree.difference(&base_tree), expected);
	}
}
