use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::{Access, Place, RecordedInput, Trace};

fn place(root: &Path) -> Place<'_> {
	Place {
		fixed: &|_| false,
		ignored: &|_| false,
		root,
		tracked: &|_| None,
	}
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
	let recorded = RecordedInput::new(&trace(one.join("a")), &place(&one)).unwrap();
	assert_eq!(recorded.difference(&place(&top.join("two"))).unwrap(), None);
	assert_eq!(
		recorded.difference(&place(&top.join("three"))).unwrap(),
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
	let recorded = RecordedInput::new(&trace(top.join("real/a")), &place(&link)).unwrap();
	let path_list: Vec<_> = recorded.path_list().collect();
	assert_eq!(path_list, [(Path::new("a"), Access::Stat)]);
}

#[test]
fn root_itself_is_an_empty_path() {
	let folder = TempDir::new().unwrap();
	let top = folder.path().canonicalize().unwrap();
	let recorded = RecordedInput::new(&trace(top.clone()), &place(&top)).unwrap();
	let path_list: Vec<_> = recorded.path_list().collect();
	assert_eq!(path_list, [(Path::new(""), Access::Stat)]);
	assert_eq!(recorded.difference(&place(&top)).unwrap(), None);
	assert!(format!("{place:?}", place = place(&top)).contains("root"));
}
