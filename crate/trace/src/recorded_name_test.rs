use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::test_support::with_plain_place;
use crate::{Access, RecordedInput, Trace};

fn difference(recorded: &RecordedInput, root: &Path) -> Option<PathBuf> {
	with_plain_place(root, |place| recorded.difference(place)).unwrap()
}

fn recorded(root: &Path, path: PathBuf) -> RecordedInput {
	with_plain_place(root, |place| RecordedInput::new(&trace(path), place)).unwrap()
}

fn trace(path: PathBuf) -> Trace {
	Trace {
		access_map: [(path, Access::Stat)].into(),
		..Trace::default()
	}
}

#[test]
fn record_of_1_worktree_holds_in_another() {
	let folder = TempDir::new().unwrap();
	let top = folder.path().canonicalize().unwrap();
	for (name, text) in [("one", "same"), ("two", "same"), ("three", "other")] {
		fs::create_dir_all(top.join(name)).unwrap();
		fs::write(top.join(name).join("a"), text).unwrap();
	}
	let one = top.join("one");
	let known = recorded(&one, one.join("a"));
	assert_eq!(difference(&known, &top.join("two")), None);
	assert_eq!(
		difference(&known, &top.join("three")),
		Some(PathBuf::from("a"))
	);
}

#[test]
fn root_given_through_a_link_is_the_same_root() {
	let folder = TempDir::new().unwrap();
	let top = folder.path().canonicalize().unwrap();
	fs::create_dir_all(top.join("real")).unwrap();
	fs::write(top.join("real/a"), "1").unwrap();
	symlink("real", top.join("link")).unwrap();
	let link = top.join("link");
	let known = recorded(&link, top.join("real/a"));
	let path_list: Vec<_> = known.path_list().collect();
	assert_eq!(path_list, [(Path::new("a"), Access::Stat)]);
}

#[test]
fn root_itself_is_an_empty_path() {
	let folder = TempDir::new().unwrap();
	let top = folder.path().canonicalize().unwrap();
	let known = recorded(&top, top.clone());
	let path_list: Vec<_> = known.path_list().collect();
	assert_eq!(path_list, [(Path::new(""), Access::Stat)]);
	assert_eq!(difference(&known, &top), None);
}
