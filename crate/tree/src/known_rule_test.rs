use std::fs;
use std::os::unix::fs::symlink;

use crate::test_support::{KnownWorktree, Repository};

fn worktree() -> KnownWorktree {
	let known = KnownWorktree::of(Repository::with_user_config());
	let repository = &known.repository;
	repository.write(".gitignore", "build/\n*.log\n");
	repository.write("source/one.rs", "one");
	repository.write("document/text.md", "text");
	repository.commit("first");
	repository.write("build/made.o", "made");
	repository.write("source/noise.log", "noise");
	repository.write("source/secret.txt", "secret");
	repository.write("document/note.md", "note");
	repository.write("fresh/inner.txt", "inner");
	known.agree("clean");
	known
}

#[test]
fn rule_of_the_root_is_edited() {
	let known = worktree();
	let repository = &known.repository;
	repository.write(".gitignore", "build/\n");
	known.agree("rule removed");
	repository.write(".gitignore", "build/\n*.log\nfresh/\n");
	known.agree("folder is ignored");
	repository.write("fresh/.gitignore", "inner.txt\n");
	known.agree("rule file inside the ignored folder");
	repository.write(".gitignore", "build/\n*.log\n");
	known.agree("folder is no longer ignored");
	repository.write("fresh/.gitignore", ".gitignore\n");
	known.agree("rule file that ignores itself");
	repository.write("fresh/.gitignore", ".gitignore\ninner.txt\n");
	known.agree("rule file that ignores itself is edited");
}

#[test]
fn rule_of_a_folder_comes_and_goes() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("document/.gitignore", "*.md\n!text.md\n");
	known.agree("new");
	repository.write("document/.gitignore", "!note.md\n");
	known.agree("edited");
	fs::rename(
		repository.path("document/.gitignore"),
		repository.path("source/.gitignore"),
	)
	.unwrap();
	known.agree("moved");
	repository.write("source/.gitignore", "*.txt\n");
	known.agree("edited there");
	fs::remove_file(repository.path("source/.gitignore")).unwrap();
	known.agree("deleted");
}

#[test]
fn rule_file_that_comes_with_a_new_folder() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("new/a.log", "a");
	repository.write("new/b.txt", "b");
	repository.write("new/.gitignore", "!a.log\nb.txt\n");
	known.agree("new folder");
	repository.write("new/.gitignore", "nothing\n");
	known.agree("its rule is edited in place");
}

#[test]
fn rule_file_that_comes_deep_in_a_new_folder() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("new/inner/b.txt", "b");
	repository.write("new/inner/.gitignore", "nothing\n");
	known.agree("new folder");
	repository.write("new/inner/.gitignore", "b.txt\n");
	known.agree("its rule is edited in place");
}

#[test]
fn rule_file_that_is_a_link() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("shared/ignore", "secret.txt\n");
	fs::remove_file(repository.path(".gitignore")).unwrap();
	symlink("shared/ignore", repository.path(".gitignore")).unwrap();
	known.agree("made a link");
	repository.write("shared/ignore", "nothing\n");
	known.agree("target edited");
	fs::remove_file(repository.path(".gitignore")).unwrap();
	repository.write(".gitignore", "*.log\n");
	known.agree("a file again");
}

#[test]
fn rule_file_replaced_by_a_link_to_the_same_content() {
	let known = worktree();
	let repository = &known.repository;
	fs::create_dir_all(repository.path("build")).unwrap();
	fs::rename(repository.path(".gitignore"), repository.path("build/rule")).unwrap();
	symlink("build/rule", repository.path(".gitignore")).unwrap();
	known.agree("a link");
}

#[test]
fn rule_file_behind_a_clean_filter() {
	let known = worktree();
	let repository = &known.repository;
	repository.run(&["config", "filter.own.clean", "git --version"]);
	repository.write(".gitattributes", ".gitignore filter=own\n");
	repository.write(".gitignore", "*.log\nsecret.txt\n");
	repository.run(&["add", ".gitignore"]);
	known.agree("filtered");
	repository.write(".gitignore", "*.log\nnothing\n");
	repository.run(&["add", ".gitignore"]);
	known.agree("edited, with the same content for git");
}

#[test]
fn rule_file_comes_with_a_commit() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("document/.gitignore", "note.md\n");
	repository.run(&["add", "document/.gitignore"]);
	known.agree("new and tracked at once");
	repository.write("document/.gitignore", "nothing\n");
	repository.run(&["add", "document/.gitignore"]);
	known.agree("edited and added");
	repository.run(&["rm", "--quiet", "--force", "document/.gitignore"]);
	known.agree("removed with git");
}

#[test]
fn rule_file_only_in_the_index() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("document/.gitignore", "note.md\n");
	repository.commit("rule");
	repository.write("document/.gitignore", "nothing\n");
	let other = repository.answer(&["hash-object", "-w", "document/.gitignore"]);
	repository.run(&["update-index", "--skip-worktree", "document/.gitignore"]);
	fs::remove_file(repository.path("document/.gitignore")).unwrap();
	known.agree("left out of the worktree");
	let changed = format!("100644,{other},document/.gitignore");
	repository.run(&["update-index", "--cacheinfo", &changed]);
	repository.run(&["update-index", "--skip-worktree", "document/.gitignore"]);
	known.agree("changed in the index");
}

#[test]
fn exclude_file_of_the_repository_and_of_the_user() {
	let known = worktree();
	let repository = &known.repository;
	repository.write(".git/info/exclude", "secret.txt\n");
	known.agree("info/exclude");
	repository.write(".git/info/exclude", "");
	known.agree("info/exclude emptied");
	let default = repository.outside("config/git/ignore");
	fs::create_dir_all(default.parent().unwrap()).unwrap();
	fs::write(&default, "secret.txt\n").unwrap();
	known.agree("default file of the user appears");
	fs::remove_file(default).unwrap();
	known.agree("and goes");
}

#[test]
fn folder_and_file_ignored_but_tracked() {
	let known = worktree();
	let repository = &known.repository;
	repository.run(&["add", "--force", "build/made.o"]);
	known.agree("ignored file added by force");
	repository.write("build/other.o", "other");
	known.agree("second file in the ignored folder");
	repository.write("build/made.o", "made again");
	known.agree("tracked file in the ignored folder edited");
	fs::rename(repository.path("build"), repository.path("elsewhere")).unwrap();
	symlink("elsewhere", repository.path("build")).unwrap();
	known.agree("ignored folder replaced by a link");
	fs::remove_file(repository.path("build")).unwrap();
	fs::rename(repository.path("elsewhere"), repository.path("build")).unwrap();
	repository.run(&["rm", "--quiet", "--force", "--cached", "build/made.o"]);
	known.agree("forced file taken out again");
}
