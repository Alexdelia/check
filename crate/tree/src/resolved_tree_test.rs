use std::fs;
use std::path::{Path, PathBuf};

use crate::ObjectId;
use crate::test_support::Repository;

const ALLOWED: [&str; 2] = ["-c", "protocol.file.allow=always"];

fn library() -> Repository {
	let library = Repository::new();
	library.write("inside", "1");
	library.commit("one");
	library
}

fn with_module(library: &Repository, path: &str) -> Repository {
	let repository = Repository::new();
	add_module(&repository, library, path);
	repository.commit("add module");
	repository
}

fn add_module(repository: &Repository, library: &Repository, path: &str) {
	repository.run(
		&[
			&ALLOWED[..],
			&[
				"submodule",
				"--quiet",
				"add",
				"--name",
				"some/name",
				library.root().to_str().unwrap(),
				path,
			],
		]
		.concat(),
	);
}

fn resolved_id(repository: &Repository, path: &str) -> (ObjectId, Vec<PathBuf>) {
	let git = repository.git();
	let resolved = git.resolved_tree(&repository.head()).unwrap();
	(
		resolved.tree.get(Path::new(path)).unwrap().id,
		resolved.absent_list,
	)
}

fn worktree_id(repository: &Repository, path: &str) -> ObjectId {
	repository.worktree_tree().get(Path::new(path)).unwrap().id
}

#[test]
fn commit_that_is_here_is_its_own_id() {
	let library = library();
	let repository = with_module(&library, "module");
	let known = (library.head(), Vec::new());
	assert_eq!(resolved_id(&repository, "module"), known);
	repository.run(&["submodule", "--quiet", "deinit", "--force", "module"]);
	assert_eq!(resolved_id(&repository, "module"), known);
}

#[test]
fn commit_that_is_not_here_is_an_absent_one() {
	let library = library();
	let repository = with_module(&library, "module");
	repository.run(&["submodule", "--quiet", "deinit", "--force", "module"]);
	fs::remove_dir_all(repository.path(".git/modules")).unwrap();
	let (absent, absent_list) = resolved_id(&repository, "module");
	assert_ne!(absent, library.head());
	assert_eq!(absent_list, [PathBuf::from("module")]);
	assert_eq!(worktree_id(&repository, "module"), absent);
}

#[test]
fn absent_submodule_of_a_submodule_changes_both() {
	let library = library();
	let middle = with_module(&library, "deep");
	let repository = with_module(&middle, "module");
	let (first, absent_list) = resolved_id(&repository, "module");
	assert_ne!(first, middle.head());
	assert_eq!(absent_list, [PathBuf::from("module/deep")]);
	assert_eq!(worktree_id(&repository, "module"), first);

	repository.run(
		&[
			&ALLOWED[..],
			&["submodule", "--quiet", "update", "--init", "--recursive"],
		]
		.concat(),
	);
	assert_eq!(
		resolved_id(&repository, "module"),
		(middle.head(), Vec::new())
	);
	assert_eq!(worktree_id(&repository, "module"), middle.head());
}
