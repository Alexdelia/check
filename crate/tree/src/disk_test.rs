use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::TempDir;

use crate::EntryKind;
use crate::disk::{OnDisk, read};

#[test]
fn every_kind_of_path_is_told_apart() {
	let directory = TempDir::new().unwrap();
	let root = directory.path();
	fs::create_dir_all(root.join("folder")).unwrap();
	fs::write(root.join("folder/file"), "content").unwrap();
	symlink("folder", root.join("link")).unwrap();
	for (path, expected) in [
		(
			"folder/file",
			OnDisk::Content(b"content".to_vec(), EntryKind::File),
		),
		(
			"link",
			OnDisk::Content(b"folder".to_vec(), EntryKind::Symlink),
		),
		("folder", OnDisk::Directory),
		("gone", OnDisk::Absent),
		("folder/file/below", OnDisk::Absent),
		("link/file", OnDisk::Absent),
	] {
		assert_eq!(read(root, Path::new(path)).unwrap(), expected, "{path}");
	}
}
