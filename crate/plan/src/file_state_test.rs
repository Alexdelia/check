use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use policy::FileState;

use crate::test_support::bench::Bench;
use crate::test_support::outcome::ready;

const LINK: &str = "[check.link]\n";
const NAME: &str = "[check.file-name]\n";

fn run_list(bench: &Bench, name: &str) -> Vec<String> {
	ready(&bench.plan(), name)
		.run_list
		.iter()
		.filter_map(|unit| unit.subject.path())
		.map(|path| path.display().to_string())
		.collect()
}

fn state(bench: &Bench, name: &str, path: &str) -> FileState {
	ready(&bench.plan(), name)
		.state_map
		.get(Path::new(path))
		.cloned()
		.unwrap_or_default()
}

fn link(bench: &Bench, target: &str, name: &str) {
	symlink(target, bench.disk.root.join(name)).unwrap();
}

#[test]
fn a_twin_is_a_file_or_a_folder_of_another_spelling() {
	let bench = Bench::new(
		NAME,
		&[
			("README.md", ""),
			("doc/b", ""),
			("Doc/a", ""),
			("other", ""),
			("readme.md", ""),
		],
	);
	let twin = |path: &str| state(&bench, "file-name", path).twin;
	assert_eq!(twin("README.md"), Some(PathBuf::from("readme.md")));
	assert_eq!(twin("readme.md"), Some(PathBuf::from("README.md")));
	assert_eq!(twin("doc/b"), Some(PathBuf::from("Doc")));
	assert_eq!(twin("other"), None);
}

#[test]
fn a_link_is_lost_when_its_target_is_nowhere() {
	let bench = Bench::new(LINK, &[("sub/a", "")]);
	link(&bench, "sub/a", "file");
	link(&bench, "sub", "folder");
	link(&bench, "gone/b", "lost");
	link(&bench, "lost", "chained");
	link(&bench, "loop", "loop");
	link(&bench, "sub/a/", "slash");
	link(&bench, "sub/", "folder-slash");
	link(&bench, "file/.", "chained-slash");
	let lost = |path: &str| state(&bench, "link", path).lost_target;
	assert_eq!(lost("file"), None);
	assert_eq!(lost("folder"), None);
	assert_eq!(lost("sub/a"), None);
	assert_eq!(lost("lost"), Some(PathBuf::from("gone/b")));
	assert_eq!(lost("chained"), Some(PathBuf::from("lost")));
	assert_eq!(lost("loop"), Some(PathBuf::from("loop")));
	assert_eq!(lost("slash"), Some(PathBuf::from("sub/a/")));
	assert_eq!(lost("folder-slash"), None);
	assert_eq!(lost("chained-slash"), Some(PathBuf::from("file/.")));
}

#[test]
fn a_link_is_judged_again_when_its_target_goes() {
	let mut bench = Bench::new(LINK, &[("sub/a", ""), ("other", "")]);
	link(&bench, "sub", "folder");
	link(&bench, "other", "file");
	bench.as_base();
	bench.pass();
	fs::remove_dir_all(bench.disk.root.join("sub")).unwrap();
	assert_eq!(run_list(&bench, "link"), ["folder"]);
}

#[test]
fn a_link_that_became_a_file_is_known_by_its_content() {
	let mut bench = Bench::new(LINK, &[("a", "")]);
	for name in ["same", "ended", "edited"] {
		link(&bench, "a", name);
	}
	bench.as_base();
	for (name, content) in [("same", "a"), ("ended", "a\n"), ("edited", "a\nb\n")] {
		fs::remove_file(bench.disk.root.join(name)).unwrap();
		bench.disk.write(name, content);
	}
	assert!(state(&bench, "link", "same").was_link);
	assert!(!state(&bench, "link", "edited").was_link);
}

#[test]
fn the_mode_of_a_file_is_told() {
	let bench = Bench::new("[check.executable]\n", &[("a", "x"), ("b", "x")]);
	fs::set_permissions(bench.disk.root.join("a"), fs::Permissions::from_mode(0o755)).unwrap();
	assert!(state(&bench, "executable", "a").is_executable);
	assert!(!state(&bench, "executable", "b").is_executable);
}
