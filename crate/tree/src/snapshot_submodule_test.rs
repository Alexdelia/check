use std::fs;
use std::os::unix::fs::symlink;

use crate::test_support::{Repository, SnapshotDirectory};

#[test]
fn submodule_stays_an_empty_folder() {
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
fn populated_submodule_is_left_alone_even_when_git_recurses() {
	let library = Repository::new();
	library.write("inside", "1");
	library.commit("one");
	let repository = Repository::new();
	repository.run(&[
		"-c",
		"protocol.file.allow=always",
		"submodule",
		"--quiet",
		"add",
		library.root().to_str().unwrap(),
		"module",
	]);
	let commit = repository.commit_id("one");
	repository.run(&["config", "submodule.recurse", "true"]);
	let module_config = repository.path(".git/modules/module/config");
	let before = fs::read(&module_config).unwrap();
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	let module = directory.file("module");
	assert_eq!(fs::read_dir(module).unwrap().count(), 0);
	assert_eq!(fs::read(module_config).unwrap(), before);
}
