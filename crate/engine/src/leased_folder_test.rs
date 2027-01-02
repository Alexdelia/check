use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use tempfile::TempDir;

use crate::leased_folder::{LEASE_NAME, LeasedFolder, lasting_parent};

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

#[test]
fn what_stands_in_the_place_of_the_folder_goes_and_what_it_leads_to_stays() {
	let folder = TempDir::new().unwrap();
	let parent = folder.path().join("check-1.tmp");
	let precious = folder.path().join("precious");
	fs::create_dir_all(precious.join("tmp")).unwrap();
	for name in ["file", "tmp/file"] {
		fs::write(precious.join(name), "1").unwrap();
	}
	let take = || LeasedFolder::take(&parent, Path::new("/p"), "a").unwrap();
	let temporary = take().temporary().to_path_buf();
	let own = temporary.parent().unwrap().to_path_buf();
	let link = |place: &Path| {
		fs::remove_dir_all(place).unwrap();
		symlink(&precious, place).unwrap();
	};
	let is_whole = || {
		assert_eq!(fs::read_dir(&temporary).unwrap().count(), 0);
		["file", "tmp/file"]
			.iter()
			.all(|name| fs::read(precious.join(name)).unwrap() == b"1")
	};

	let leased = take();
	link(leased.temporary());
	drop(leased);
	assert!(is_whole());
	link(&temporary);
	drop(take());
	assert!(is_whole());
	link(&own);
	drop(take());
	assert!(is_whole());
	fs::remove_dir(&temporary).unwrap();
	fs::write(&temporary, "file").unwrap();
	assert_eq!(take().temporary(), temporary);
	assert!(is_whole());
	fs::remove_file(own.join(LEASE_NAME)).unwrap();
	symlink(precious.join("file"), own.join(LEASE_NAME)).unwrap();
	drop(take());
	assert!(is_whole());
}

#[test]
fn folder_that_cannot_be_made_is_named() {
	let folder = TempDir::new().unwrap();
	let parent = folder.path().join("check-1.tmp");
	let leased = LeasedFolder::take(&parent, Path::new("/p"), "a").unwrap();
	let own = leased.temporary().parent().unwrap().to_path_buf();
	drop(leased);
	fs::remove_dir_all(own.join("tmp")).unwrap();
	fs::set_permissions(&own, Permissions::from_mode(0o500)).unwrap();
	let refused = LeasedFolder::take(&parent, Path::new("/p"), "a");
	fs::set_permissions(&own, Permissions::from_mode(0o700)).unwrap();
	if let Err(error) = refused {
		let text = error.to_string();
		assert!(text.starts_with(own.to_str().unwrap()), "{text}");
	}
}
