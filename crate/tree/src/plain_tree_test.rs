use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::test_support::{Repository, file, tree_of};
use crate::{EntryKind, plain_tree};

#[test]
fn tree_without_git_is_the_one_git_would_see() {
	let repository = Repository::new();
	repository.write(".gitignore", "*.log\nout/\n!kept.log\n");
	repository.write(".hidden/file", "1");
	repository.write("folder/.gitignore", "local\n");
	repository.write("folder/local", "1");
	repository.write("folder/file", "2");
	repository.write("kept.log", "1");
	repository.write("noise.log", "1");
	repository.write("out/file", "1");
	repository.write(".ignore", "folder\n");
	repository.write("run", "1");
	repository.set_mode("run", 0o755);
	symlink("nowhere", repository.path("link")).unwrap();
	symlink("folder", repository.path("link-to-folder")).unwrap();
	let seen_by_git = repository.worktree_tree();
	fs::remove_dir_all(repository.path(".git")).unwrap();
	let tree = plain_tree(repository.root()).unwrap();
	assert_eq!(tree, seen_by_git);
	assert_eq!(tree.len(), 9);
	assert_eq!(
		tree.get(Path::new("run")).map(|entry| entry.kind),
		Some(EntryKind::Executable)
	);
}

#[test]
fn git_folder_exclude_file_and_parent_are_ignored() {
	let repository = Repository::new();
	repository.write(".git/info/exclude", "excluded\n");
	repository.write("excluded", "1");
	repository.write("below/kept", "1");
	repository.write(".gitignore", "kept\n");
	assert_eq!(
		plain_tree(repository.root()).unwrap(),
		tree_of(&[(".gitignore", file("kept\n")), ("excluded", file("1"))])
	);
	assert_eq!(
		plain_tree(&repository.path("below")).unwrap(),
		tree_of(&[("kept", file("1"))])
	);
}

#[test]
fn many_files_are_all_hashed() {
	let repository = Repository::new();
	for number in 0..100_u32 {
		repository.write(&number.to_string(), &number.to_string());
	}
	let tree = plain_tree(repository.root()).unwrap();
	assert_eq!(tree.len(), 100);
	assert!(
		tree.iter()
			.all(|located| *located.1 == file(located.0.to_str().unwrap()))
	);
}

#[test]
fn unreadable_file_folder_and_missing_root_are_errors_naming_them() {
	let repository = Repository::new();
	repository.write("folder/secret", "1");
	repository.set_mode("folder/secret", 0o000);
	let file_error = plain_tree(repository.root()).unwrap_err();
	assert_eq!(file_error.kind(), ErrorKind::PermissionDenied);
	assert!(file_error.to_string().contains("folder/secret"));
	repository.set_mode("folder", 0o000);
	let folder_error = plain_tree(repository.root()).unwrap_err();
	repository.set_mode("folder", 0o755);
	assert_eq!(folder_error.kind(), ErrorKind::PermissionDenied);
	assert!(folder_error.to_string().contains("folder"));
	let missing = plain_tree(&repository.path("gone")).unwrap_err();
	assert_eq!(missing.kind(), ErrorKind::NotFound);
	assert!(missing.to_string().contains("gone"));
}

#[test]
fn hash_is_sha1() {
	let repository = Repository::with_format("sha256");
	repository.write("file", "1");
	assert_eq!(
		plain_tree(repository.root()).unwrap(),
		tree_of(&[("file", file("1"))])
	);
}
