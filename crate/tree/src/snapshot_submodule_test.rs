use std::fs;
use std::os::unix::fs::symlink;

use crate::ObjectId;
use crate::test_support::{Repository, SnapshotDirectory};

fn library() -> Repository {
	let library = Repository::new();
	library.write("inside", "1");
	library.commit("one");
	library
}

fn add_module(repository: &Repository, library: &Repository, path: &str) {
	repository.run(&[
		"-c",
		"protocol.file.allow=always",
		"submodule",
		"--quiet",
		"add",
		library.root().to_str().unwrap(),
		path,
	]);
}

fn with_absent_module() -> (Repository, ObjectId) {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.run(&["add", "file"]);
	let commit_id = "1".repeat(40);
	repository.run(&[
		"update-index",
		"--add",
		"--cacheinfo",
		&format!("160000,{commit_id},folder/module"),
	]);
	let commit = repository.commit_index_id("one");
	(repository, commit)
}

#[test]
fn submodule_that_is_not_here_is_an_empty_folder() {
	let (repository, commit) = with_absent_module();
	let directory = SnapshotDirectory::new(&repository);
	for _ in 0..2_u8 {
		drop(directory.open(&repository, &commit));
		let module = directory.file("folder/module");
		assert_eq!(fs::read_dir(&module).unwrap().count(), 0);
		fs::write(module.join("leftover"), "1").unwrap();
	}
	let outside = repository.outside("outside");
	fs::create_dir_all(&outside).unwrap();
	let module = directory.file("folder/module");
	fs::remove_dir_all(&module).unwrap();
	symlink(&outside, &module).unwrap();
	drop(directory.open(&repository, &commit));
	assert!(fs::symlink_metadata(&module).unwrap().is_dir());
}

#[test]
fn submodule_holds_the_files_of_the_recorded_commit() {
	let repository = Repository::new();
	add_module(&repository, &library(), "module");
	let first = repository.commit_id("one");
	repository.write("module/inside", "2");
	repository.write("module/new", "2");
	let module = repository.path("module");
	repository.run_in(&module, &["add", "--all"]);
	repository.run_in(&module, &["commit", "--quiet", "--message", "two"]);
	let second = repository.commit_id("two");
	repository.run_in(&module, &["checkout", "--quiet", "HEAD~1"]);

	let directory = SnapshotDirectory::new(&repository);
	let inside = directory.file("module/inside");
	for _ in 0..2_u8 {
		drop(directory.open(&repository, &second));
		assert_eq!(fs::read_to_string(&inside).unwrap(), "2");
		assert_eq!(directory.answer(&repository, &["status", "--short"]), "");
		fs::write(&inside, "changed by a check").unwrap();
		fs::write(directory.file("module/leftover"), "1").unwrap();
	}
	drop(directory.open(&repository, &first));
	assert_eq!(fs::read_to_string(&inside).unwrap(), "1");
	for name in ["module/leftover", "module/new"] {
		assert!(!directory.file(name).exists(), "{name}");
	}
}

#[test]
fn submodule_of_a_submodule_is_filled() {
	let library = library();
	let middle = Repository::new();
	add_module(&middle, &library, "deep");
	middle.commit("one");
	let repository = Repository::new();
	add_module(&repository, &middle, "module");
	repository.run(&[
		"-c",
		"protocol.file.allow=always",
		"submodule",
		"--quiet",
		"update",
		"--init",
		"--recursive",
	]);
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	let inside = directory.file("module/deep/inside");
	assert_eq!(fs::read_to_string(inside).unwrap(), "1");
}

#[test]
fn submodule_repository_is_left_alone_even_when_git_recurses() {
	let repository = Repository::new();
	add_module(&repository, &library(), "module");
	let commit = repository.commit_id("one");
	repository.run(&["config", "submodule.recurse", "true"]);
	let before = repository.git_folder_content();
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	assert!(directory.file("module/inside").is_file());
	assert_eq!(repository.git_folder_content(), before);
}
