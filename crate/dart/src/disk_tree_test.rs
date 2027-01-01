use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use tempfile::TempDir;

use crate::{DartTree as _, DiskTree};

#[test]
fn folder_or_missing_file_has_no_content() {
	let folder = TempDir::new().unwrap();
	fs::create_dir_all(folder.path().join("a.dart")).unwrap();
	fs::write(folder.path().join("b.dart"), "").unwrap();
	symlink("round.dart", folder.path().join("round.dart")).unwrap();
	let tree = DiskTree::new(folder.path());
	for path in [
		"a.dart",
		"b.dart/c.dart",
		"lost.dart",
		"round.dart",
		&"x".repeat(300),
	] {
		assert_eq!(tree.content(Path::new(path)).unwrap(), None, "{path}");
	}
	assert!(tree.content(Path::new("b.dart")).unwrap().is_some());
	assert_eq!(tree.dart_file_list(Path::new("lost")).unwrap().len(), 0);
}

#[test]
fn file_that_may_not_be_read_is_an_error() {
	let folder = TempDir::new().unwrap();
	let place = folder.path().join("a.dart");
	fs::write(&place, "").unwrap();
	fs::set_permissions(&place, Permissions::from_mode(0o000)).unwrap();
	let kind = |error: io::Error| error.kind();
	assert_eq!(
		DiskTree::new(folder.path())
			.content(Path::new("a.dart"))
			.err()
			.map(kind),
		fs::read(&place).err().map(kind)
	);
}
