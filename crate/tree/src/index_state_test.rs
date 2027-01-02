use crate::ObjectId;
use crate::test_support::Repository;

fn state(repository: &Repository) -> Option<ObjectId> {
	repository
		.git()
		.index_state(&repository.path(".git/index"))
}

fn with_file_list() -> Repository {
	let repository = Repository::new();
	for name in ["a", "b", "c"] {
		repository.write(name, "1");
	}
	repository.commit("one");
	repository.write("new", "");
	repository
}

#[test]
fn every_change_of_an_entry_is_another_state() {
	for form in ["--no-split-index", "--split-index"] {
		let repository = with_file_list();
		repository.run(&["update-index", form]);
		let mut state_list = vec![state(&repository)];
		for change in [
			["update-index", "--chmod=+x", "a"].as_slice(),
			&["update-index", "--assume-unchanged", "a"],
			&["update-index", "--skip-worktree", "b"],
			&["add", "--intent-to-add", "new"],
			&["add", "new"],
			&["rm", "--quiet", "--cached", "c"],
		] {
			repository.run(change);
			let found = state(&repository);
			assert!(found.is_some(), "{form} {change:?}");
			assert!(!state_list.contains(&found), "{form} {change:?}");
			state_list.push(found);
		}
	}
}

#[test]
fn look_of_git_at_a_file_is_no_other_state() {
	let repository = with_file_list();
	let before = state(&repository);
	repository.write("a", "2");
	repository.write("a", "1");
	repository.run(&["update-index", "--refresh"]);
	repository.run(&["update-index", "--index-version", "4"]);
	assert_eq!(state(&repository), before);
}

#[test]
fn index_git_answers_from_without_a_look_has_no_state() {
	let repository = with_file_list();
	repository.run(&["update-index", "--force-untracked-cache"]);
	repository.run(&["status"]);
	assert_eq!(state(&repository), None);
	repository.run(&["update-index", "--no-untracked-cache"]);
	assert!(state(&repository).is_some());
	repository.write(".git/index", "junk");
	assert_eq!(state(&repository), None);
}

#[test]
fn repository_without_an_index_has_the_state_of_none() {
	let repository = Repository::new();
	let before = state(&repository);
	assert!(before.is_some());
	repository.write("a", "1");
	repository.run(&["add", "a"]);
	assert_ne!(state(&repository), before);
}
