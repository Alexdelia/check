use std::fs::{self, File, FileTimes, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

use lockfile::LockFile;
use tempfile::TempDir;

use crate::private_folder::PrivateFolder;

struct Place {
	folder: TempDir,
}

impl Place {
	fn name_list(&self) -> Vec<PathBuf> {
		let mut name_list: Vec<PathBuf> = fs::read_dir(self.parent())
			.unwrap()
			.map(|entry| entry.unwrap().file_name().into())
			.filter(|name| name != Path::new("creation.lock"))
			.collect();
		name_list.sort();
		name_list
	}

	fn new() -> Self {
		Self {
			folder: TempDir::new().unwrap(),
		}
	}

	fn parent(&self) -> PathBuf {
		self.folder.path().join("check.tmp")
	}
}

fn age(folder: &Path, age: Duration) {
	let handle = File::open(folder).unwrap();
	let now = handle.metadata().unwrap().modified().unwrap();
	handle
		.set_times(FileTimes::new().set_modified(now.checked_sub(age).unwrap()))
		.unwrap();
}

fn leave_read_only(folder: &Path) {
	let deep = folder.join("1/tmp/keep/deep");
	fs::create_dir_all(&deep).unwrap();
	fs::write(deep.join("file"), "1").unwrap();
	for place in [&deep, deep.parent().unwrap()] {
		fs::set_permissions(place, Permissions::from_mode(0o555)).unwrap();
	}
}

#[test]
fn read_only_folder_of_a_tool_goes_with_the_run() {
	let place = Place::new();
	let private = PrivateFolder::create(&place.parent()).unwrap();
	leave_read_only(private.path());

	drop(private);

	assert_eq!(place.name_list(), Vec::<PathBuf>::new());
}

#[test]
fn folder_of_a_dead_run_is_removed_by_the_next_one() {
	let place = Place::new();
	drop(PrivateFolder::create(&place.parent()).unwrap());
	let killed = place.parent().join("killed");
	leave_read_only(&killed);
	fs::write(killed.join("lock"), "").unwrap();
	let halfway = place.parent().join("halfway");
	leave_read_only(&halfway);
	age(&halfway, Duration::from_hours(25));
	let young = place.parent().join("young");
	fs::create_dir_all(&young).unwrap();
	let held = place.parent().join("held");
	fs::create_dir_all(&held).unwrap();
	let _lock = LockFile::exclusive(&held.join("lock")).unwrap();

	drop(PrivateFolder::create(&place.parent()).unwrap());

	assert_eq!(
		place.name_list(),
		[PathBuf::from("held"), PathBuf::from("young")]
	);
}

#[test]
fn parent_that_others_can_write_in_is_refused() {
	let place = Place::new();
	let parent = place.parent();
	let refused = || {
		let error = PrivateFolder::create(&parent).unwrap_err();
		assert_eq!(error.kind(), ErrorKind::PermissionDenied);
		assert!(
			error.to_string().contains(&*parent.to_string_lossy()),
			"{error}"
		);
	};
	fs::create_dir_all(&parent).unwrap();
	fs::set_permissions(&parent, Permissions::from_mode(0o777)).unwrap();
	refused();
	assert_eq!(fs::metadata(&parent).unwrap().mode() & 0o777, 0o777);
	assert_eq!(place.name_list(), Vec::<PathBuf>::new());

	fs::remove_dir(&parent).unwrap();
	let elsewhere = place.folder.path().join("elsewhere");
	fs::create_dir_all(&elsewhere).unwrap();
	fs::set_permissions(&elsewhere, Permissions::from_mode(0o700)).unwrap();
	symlink(&elsewhere, &parent).unwrap();
	refused();
	assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
}
