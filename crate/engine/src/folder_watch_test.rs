use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::yield_now;
use std::time::SystemTime;

use tempfile::TempDir;

use crate::folder_watch::{FolderWatch, Stir};
use crate::start_mark::start_time;

const INDEX: &str = "git/index";
const WATCHED_LIST: [&str; 3] = ["", "part", "none"];

fn come_and_go(root: &Path, name: &str) {
	fs::write(root.join(name), "").unwrap();
	fs::remove_file(root.join(name)).unwrap();
}

fn new_file(root: &Path, name: &str, started: SystemTime) {
	let draft = root.join("elsewhere").join("draft");
	loop {
		fs::write(&draft, "").unwrap();
		if fs::metadata(&draft).unwrap().created().unwrap() > started {
			fs::rename(&draft, root.join(name)).unwrap();
			return;
		}
		fs::remove_file(&draft).unwrap();
		yield_now();
	}
}

fn stir(change: &dyn Fn(&Path, SystemTime)) -> Stir {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	for name in ["elsewhere", "git", "part"] {
		fs::create_dir_all(root.join(name)).unwrap();
	}
	for name in [INDEX, "part/a"] {
		fs::write(root.join(name), "a").unwrap();
	}
	let started = start_time(&root.join("elsewhere")).unwrap();
	let folder_set = WATCHED_LIST.map(PathBuf::from).into();
	let watch = FolderWatch::of(root, Some(&root.join("git")), folder_set, started);
	loop {
		change(root, started);
		let found = watch.stir(root);
		if found != Stir::default() || start_time(&root.join("elsewhere")).unwrap() > started {
			return found;
		}
	}
}

fn stirred(folder_list: &[&str]) -> BTreeSet<PathBuf> {
	folder_list.iter().map(PathBuf::from).collect()
}

#[test]
fn folder_where_nothing_came_or_went_is_quiet() {
	assert_eq!(stir(&|_, _| {}), Stir::default());
	assert_eq!(
		stir(&|root, _| fs::write(root.join("part/a"), "b").unwrap()),
		Stir::default()
	);
}

#[test]
fn file_that_came_and_went_stirs_its_folder() {
	assert_eq!(
		stir(&|root, _| come_and_go(root, "part/b")).folder_set,
		stirred(&["part"])
	);
	assert_eq!(
		stir(&|root, _| {
			fs::create_dir_all(root.join("none")).unwrap();
			fs::remove_dir(root.join("none")).unwrap();
		})
		.folder_set,
		stirred(&[""])
	);
}

#[test]
fn new_file_that_is_still_there_explains_its_folder() {
	assert_eq!(
		stir(&|root, started| new_file(root, "part/b", started)),
		Stir::default()
	);
}

#[test]
fn new_file_explains_nothing_when_git_changed_the_files_too() {
	let found = stir(&|root, started| {
		new_file(root, "part/b", started);
		new_file(root, INDEX, started);
	});

	assert!(found.is_git_moved);
	assert_eq!(found.folder_set, stirred(&["part"]));
}
