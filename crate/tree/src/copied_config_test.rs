use std::fs;

use crate::test_support::{Repository, SnapshotDirectory};

const VALUE_LIST: [(&str, &str); 7] = [
	("a.key", "x \"y\" \\ z ; # \t end "),
	("a.key2", "two\nlines"),
	("a.b.c.key", ""),
	("a.s \"q\" \\ ].key", "sub"),
	("branch.feat/x.merge", "refs/heads/feat/x"),
	("filter.up.clean", "tr a-z A-Z"),
	("url.git@example.invalid:.insteadOf", "https://example.invalid/"),
];

fn with_file() -> (Repository, SnapshotDirectory) {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.commit("one");
	let directory = SnapshotDirectory::new(&repository);
	(repository, directory)
}

#[test]
fn every_value_is_read_in_the_copy_as_it_is_in_the_repository() {
	let (repository, directory) = with_file();
	for (key, value) in VALUE_LIST {
		repository.run(&["config", key, value]);
		repository.run(&["config", "--add", key, "again"]);
	}
	fs::write(repository.outside("more"), "[more]\n\tset\n").unwrap();
	repository.run(&["config", "include.path", "../../more"]);
	repository.run(&["config", "includeIf.gitdir:/nowhere/.path", "../../none"]);
	drop(directory.open_staged(&repository));
	for (key, _) in VALUE_LIST {
		let question = ["config", "--null", "--get-all", key];
		assert_eq!(
			directory.answer(&repository, &question),
			repository.answer(&question),
			"{key}"
		);
	}
	let question = ["config", "--type=bool", "--get", "more.set"];
	assert_eq!(directory.answer(&repository, &question), "true");
	let list = directory.answer(&repository, &["config", "--local", "--name-only", "--list"]);
	assert!(!list.contains("include"), "{list}");
}

#[test]
fn what_git_starts_or_finds_by_itself_stays_out_of_the_copy() {
	let (repository, directory) = with_file();
	for (key, value) in [
		("core.editor", "/nowhere/editor"),
		("core.fsmonitor", "/nowhere/monitor"),
		("core.hooksPath", "/nowhere/hooks"),
		("core.sshCommand", "/nowhere/ssh"),
		("hook.mine.command", "/nowhere/hook"),
		("hook.mine.event", "pre-commit"),
	] {
		repository.run(&["config", key, value]);
	}
	drop(directory.open_staged(&repository));
	let text = fs::read_to_string(directory.file(".git/config")).unwrap();
	assert!(!text.contains("nowhere"), "{text}");
}

#[test]
fn configuration_of_1_worktree_is_in_its_copy() {
	let (repository, directory) = with_file();
	repository.run(&["config", "extensions.worktreeConfig", "true"]);
	repository.run(&["config", "--worktree", "own.key", "1"]);
	drop(directory.open_staged(&repository));
	assert_eq!(
		directory.answer(&repository, &["config", "--get", "own.key"]),
		"1"
	);
}

#[test]
fn file_behind_a_filter_of_the_repository_is_clean_in_the_copy() {
	let (repository, directory) = with_file();
	repository.run(&["config", "filter.up.clean", "tr a-z A-Z"]);
	repository.run(&["config", "filter.up.smudge", "tr A-Z a-z"]);
	repository.write(".gitattributes", "*.txt filter=up\n");
	repository.write("a.txt", "one\n");
	let commit = repository.commit_id("two");
	drop(directory.open(&repository, &commit));
	assert_eq!(fs::read(directory.file("a.txt")).unwrap(), b"one\n");
	fs::write(directory.file("a.txt"), "one\n").unwrap();
	assert_eq!(directory.answer(&repository, &["status", "--porcelain"]), "");
}
