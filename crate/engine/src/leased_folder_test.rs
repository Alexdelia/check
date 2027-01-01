use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::leased_folder::{LeasedFolder, lasting_parent};

#[test]
fn folder_is_the_same_for_each_run_and_empty_before_and_after() {
	let folder = TempDir::new().unwrap();
	let parent = folder.path().join("check-1.tmp");
	let take =
		|root: &str, check: &str| LeasedFolder::take(&parent, Path::new(root), check).unwrap();
	let first = take("/p", "a");
	let path = first.temporary().to_path_buf();
	fs::create_dir_all(path.join("made")).unwrap();
	fs::write(path.join("made/file"), "").unwrap();

	let second = take("/p", "a");
	assert_eq!(
		second.temporary().parent().unwrap().display().to_string(),
		format!("{first}-2", first = path.parent().unwrap().display())
	);
	for other in [take("/p", "b"), take("/q", "a")] {
		assert_ne!(other.temporary(), path);
	}
	drop(first);
	assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
	fs::write(path.join("late"), "").unwrap();
	let again = take("/p", "a");
	assert_eq!(again.temporary(), path);
	assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
}

#[test]
fn folder_of_a_shell_that_ends_is_no_parent() {
	for (parent, expected) in [
		("/tmp/nix-shell.Ab1/check-1.tmp", "/tmp/check-1.tmp"),
		("/tmp/nix-build-a.drv-0/check-1.tmp", "/tmp/check-1.tmp"),
		("/tmp/check-1.tmp", "/tmp/check-1.tmp"),
		(
			"/tmp/nix-shell.Ab1/x/check-1.tmp",
			"/tmp/nix-shell.Ab1/x/check-1.tmp",
		),
	] {
		assert_eq!(lasting_parent(Path::new(parent)), Path::new(expected));
	}
}
