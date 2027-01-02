use crate::test_support::{KnownWorktree, Repository, file, tree_of};
use crate::{Entry, EntryKind, Tree};

fn executable(text: &str) -> Entry {
	Entry {
		kind: EntryKind::Executable,
		..file(text)
	}
}

fn without_file_mode() -> Repository {
	let repository = Repository::new();
	repository.write("plain", "1");
	repository.write("run", "1");
	repository.set_mode("run", 0o755);
	repository.commit("one");
	repository.run(&["config", "core.fileMode", "false"]);
	repository.set_mode("plain", 0o755);
	repository.set_mode("run", 0o644);
	repository
}

fn known_tree(repository: &Repository) -> Tree {
	repository.worktree_tree()
}

#[test]
fn mode_of_the_index_counts_when_git_ignores_the_one_of_the_disk() {
	let repository = without_file_mode();
	assert_eq!(
		known_tree(&repository),
		tree_of(&[("plain", file("1")), ("run", executable("1"))])
	);
	repository.write("plain", "2");
	repository.write("run", "2");
	assert_eq!(
		known_tree(&repository),
		tree_of(&[("plain", file("2")), ("run", executable("2"))])
	);
}

#[test]
fn untracked_file_has_no_execute_bit_when_git_ignores_the_mode() {
	let repository = without_file_mode();
	repository.write("new", "1");
	repository.set_mode("new", 0o755);
	assert_eq!(
		known_tree(&repository),
		tree_of(&[
			("new", file("1")),
			("plain", file("1")),
			("run", executable("1")),
		])
	);
}

#[test]
fn mode_of_the_disk_counts_when_git_goes_by_it() {
	let repository = without_file_mode();
	repository.run(&["config", "core.fileMode", "true"]);
	assert_eq!(
		known_tree(&repository),
		tree_of(&[("plain", executable("1")), ("run", file("1"))])
	);
}

#[test]
fn remembered_file_has_the_mode_of_the_index_and_of_the_setting_of_now() {
	let known = KnownWorktree::of(without_file_mode());
	let repository = &known.repository;
	repository.write("new", "1");
	repository.set_mode("new", 0o755);
	repository.write("plain", "2");
	known.agree("git ignores the mode");
	repository.run(&["add", "--intent-to-add", "new"]);
	repository.run(&["update-index", "--chmod=+x", "new", "plain"]);
	known.agree("index has another mode");
	repository.run(&["config", "core.fileMode", "true"]);
	known.agree("git goes by the mode");
	repository.run(&["config", "core.fileMode", "false"]);
	known.agree("git ignores the mode again");
}
