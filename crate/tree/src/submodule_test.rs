use std::fs;
use std::path::Path;

use crate::test_support::Repository;
use crate::{Entry, EntryKind, Git, ObjectId};

fn head_of_module(repository: &Repository) -> ObjectId {
	let head = repository.answer_in(&repository.path("module"), &["rev-parse", "HEAD"]);
	ObjectId::parse(head.as_bytes()).unwrap()
}

fn module_id(repository: &Repository) -> Option<ObjectId> {
	repository
		.worktree_tree()
		.get(Path::new("module"))
		.map(|entry| {
			assert_eq!(entry.kind, EntryKind::Submodule);
			entry.id
		})
}

fn with_module() -> Repository {
	let repository = Repository::new();
	repository.write("module/file", "1");
	repository.write("file", "1");
	let module = repository.path("module");
	repository.run_in(&module, &["init", "--quiet"]);
	repository.run_in(&module, &["add", "--all"]);
	repository.run_in(&module, &["commit", "--quiet", "--message", "one"]);
	repository.commit("add module");
	repository
}

#[test]
fn clean_submodule_is_its_head_commit() {
	let repository = with_module();
	assert_eq!(module_id(&repository), Some(head_of_module(&repository)));
	assert_eq!(repository.worktree_tree().len(), 2);
	let module = repository.path("module");
	repository.run_in(
		&module,
		&["commit", "--quiet", "--allow-empty", "--message", "two"],
	);
	assert_eq!(module_id(&repository), Some(head_of_module(&repository)));
}

#[test]
fn dirty_submodule_changes_with_its_content() {
	let repository = with_module();
	let clean = module_id(&repository);
	repository.write("module/file", "2");
	let modified = module_id(&repository);
	repository.write("module/file", "3");
	let modified_again = module_id(&repository);
	repository.write("module/untracked", "1");
	let with_untracked = module_id(&repository);
	let id_list = [clean, modified, modified_again, with_untracked];
	for (position, id) in id_list.iter().enumerate() {
		assert!(id.is_some());
		assert!(!id_list[..position].contains(id));
	}
	assert_eq!(module_id(&repository), with_untracked);
	repository.write("module/file", "1");
	fs::remove_file(repository.path("module/untracked")).unwrap();
	assert_eq!(module_id(&repository), clean);
}

#[test]
fn change_hidden_from_the_status_of_the_submodule_is_seen() {
	let repository = with_module();
	let clean = module_id(&repository);
	fs::write(
		repository.outside(".gitconfig"),
		"[status]\n\tshowUntrackedFiles = no\n",
	)
	.unwrap();
	let by_user = repository
		.fresh_capture()
		.inheriting("GIT_CONFIG_GLOBAL", repository.outside(".gitconfig"));
	let git = Git::discover(&by_user, repository.root()).unwrap().unwrap();
	let id_of_module = || {
		let tree = git.worktree_tree().unwrap().tree;
		tree.get(Path::new("module")).map(|entry| entry.id)
	};
	assert_eq!(id_of_module(), clean);
	repository.write("module/untracked", "1");
	let with_untracked = id_of_module();
	assert_ne!(with_untracked, clean);
	fs::remove_file(repository.path("module/untracked")).unwrap();
	repository.run_in(
		&repository.path("module"),
		&["update-index", "--assume-unchanged", "file"],
	);
	repository.write("module/file", "changed");
	let with_overlooked = id_of_module();
	assert_ne!(with_overlooked, clean);
	assert_ne!(with_overlooked, with_untracked);
}

#[test]
fn deleted_submodule_is_gone_and_unpopulated_one_is_absent() {
	let repository = with_module();
	let recorded = module_id(&repository);
	let module = repository.path("module");
	fs::remove_dir_all(&module).unwrap();
	assert_eq!(module_id(&repository), None);
	fs::create_dir_all(&module).unwrap();
	let absent = module_id(&repository);
	assert!(absent.is_some());
	assert_ne!(absent, recorded);
	repository.run(&["update-index", "--assume-unchanged", "module"]);
	assert_eq!(module_id(&repository), absent);
}

#[test]
fn submodule_without_its_repository_changes_with_its_files() {
	let repository = with_module();
	let recorded = module_id(&repository);
	fs::remove_dir_all(repository.path("module/.git")).unwrap();
	let without_repository = module_id(&repository);
	repository.write("module/file", "2");
	let modified = module_id(&repository);
	assert_eq!(repository.answer(&["status", "--porcelain"]), "");
	assert_ne!(without_repository, recorded);
	assert_ne!(modified, recorded);
	assert_ne!(modified, without_repository);
}

#[test]
fn submodule_replaced_by_a_file_is_a_file() {
	let repository = with_module();
	fs::remove_dir_all(repository.path("module")).unwrap();
	repository.write("module", "1");
	let tree = repository.worktree_tree();
	assert_eq!(
		tree.get(Path::new("module")).map(|entry| entry.kind),
		Some(EntryKind::File)
	);
}

#[test]
fn hook_variables_do_not_reach_the_submodule() {
	let repository = with_module();
	repository.run_in(
		&repository.path("module"),
		&["commit", "--quiet", "--allow-empty", "--message", "two"],
	);
	let expected = Entry {
		id: head_of_module(&repository),
		kind: EntryKind::Submodule,
	};
	let hook = repository
		.fresh_capture()
		.inheriting("GIT_DIR", repository.path(".git"))
		.inheriting("GIT_INDEX_FILE", ".git/index");
	let git = Git::discover(&hook, repository.root()).unwrap().unwrap();
	let tree = git.worktree_tree().unwrap().tree;
	assert_eq!(tree.get(Path::new("module")), Some(&expected));
}
