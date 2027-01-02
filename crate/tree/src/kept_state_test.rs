use std::fs;

use crate::test_support::{Repository, SnapshotDirectory};

#[test]
fn snapshot_keeps_the_state_of_a_tool_and_nothing_else() {
	let repository = Repository::new();
	repository.write("app[1]/pubspec.yaml", "");
	repository.write(".gitignore", "*.log\nbuild/\n.tox/\n");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	let snapshot = directory.open(&repository, &commit);
	let root = snapshot.root().to_path_buf();
	drop(snapshot);
	let kept_list = [
		".dart_tool/a",
		"app[1]/.dart_tool/a",
		"app[1]/build/test_cache/a",
		".mypy_cache/3.13/a",
		".tox/a",
	];
	let gone_list = ["app[1]/build/b", "build/test_cache/a", "a.log", ".venv/a"];
	for name in kept_list.iter().chain(&gone_list) {
		let path = root.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, "1").unwrap();
	}
	let again = directory.open(&repository, &commit);
	for name in kept_list {
		assert!(root.join(name).exists(), "{name}");
	}
	for name in gone_list {
		assert!(!root.join(name).exists(), "{name}");
	}
	again.forget_state().unwrap();
	assert!(!root.join(".tox").exists());
}

#[test]
fn snapshot_holds_the_own_exclude_file_of_the_repository() {
	let repository = Repository::new();
	repository.write("a", "1");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	for text in ["hidden\n", "other\n"] {
		repository.write(".git/info/exclude", text);
		let snapshot = directory.open(&repository, &commit);
		let found = fs::read_to_string(snapshot.root().join(".git/info/exclude")).unwrap();
		assert_eq!(found, text);
	}
}
