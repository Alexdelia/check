use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use capture::{Call, Capture as _};

use crate::test_support::{Repository, SnapshotDirectory};
use crate::{Git, ObjectId, Snapshot};

const QUESTION_LIST: [&[&str]; 20] = [
	&["branch", "--show-current"],
	&["cherry", "-v", "origin/main"],
	&["config", "--get", "remote.origin.url"],
	&["describe", "--tags"],
	&["diff", "--cached", "--check"],
	&["diff", "--cached", "--name-only"],
	&["diff", "--cached", "--name-only", "--diff-filter=ACM", "-z"],
	&["diff", "--name-only", "origin/main...HEAD"],
	&["for-each-ref"],
	&["log", "--all", "--format=%H %D %s %N"],
	&["ls-files", "--stage"],
	&["reflog", "--format=%gs"],
	&["rev-parse", "--abbrev-ref", "HEAD"],
	&["rev-parse", "--abbrev-ref", "origin/HEAD"],
	&["rev-parse", "--is-shallow-repository"],
	&["rev-parse", "HEAD", "ORIG_HEAD"],
	&["stash", "list"],
	&["status", "--porcelain", "--branch"],
	&["tag", "--list", "--format=%(refname) %(contents:subject)"],
	&["var", "GIT_DEFAULT_BRANCH"],
];
const WRITING_LIST: [&[&str]; 12] = [
	&["commit", "--quiet", "--all", "--message", "tool"],
	&["tag", "tool"],
	&["tag", "--delete", "v1"],
	&["branch", "--force", "other", "HEAD"],
	&["config", "my.key", "tool"],
	&["remote", "set-url", "origin", "elsewhere"],
	&["stash", "push", "--quiet", "--include-untracked"],
	&["switch", "--quiet", "--create", "tool"],
	&["reset", "--quiet", "--hard", "HEAD~1"],
	&["update-ref", "-d", "refs/remotes/origin/main"],
	&["pack-refs", "--all", "--prune"],
	&["gc", "--quiet", "--prune=now"],
];

fn told_list(repository: &Repository, start: &Path) -> Vec<String> {
	QUESTION_LIST
		.iter()
		.map(|question| told(repository, start, question))
		.collect()
}

fn told(repository: &Repository, start: &Path, question: &[&str]) -> String {
	let call = Call::new("git", start).argument_list(question.iter().copied());
	let captured = repository.capture().run(&call).unwrap();
	format!(
		"{question:?}: {code:?} {text}",
		code = captured.code,
		text = String::from_utf8_lossy(&captured.stdout)
	)
}

fn lived_in(format: &str) -> Repository {
	let repository = Repository::with_format(format);
	repository.write("a.txt", "1\n");
	repository.write("b.txt", "1\n");
	let first = repository.commit_id("one");
	repository.run(&["tag", "--annotate", "v1", "--message", "first tag"]);
	repository.track("origin/main", &first);
	repository.run(&[
		"symbolic-ref",
		"refs/remotes/origin/HEAD",
		"refs/remotes/origin/main",
	]);
	repository.run(&["remote", "add", "origin", "https://user:secret@example.invalid/a"]);
	repository.run(&["config", "core.quotePath", "false"]);
	repository.write("b.txt", "stashed\n");
	repository.run(&["stash", "push", "--quiet"]);
	repository.write("a.txt", "2\n");
	repository.commit("two");
	repository.run(&["notes", "add", "--message", "noted"]);
	repository.run(&["branch", "other", "HEAD~1"]);
	repository.run(&["reset", "--quiet", "--soft", "HEAD"]);
	repository.write("\u{e4}.txt", "BAD \n");
	repository.run(&["add", "--all"]);
	repository
}

fn assert_same_answer(repository: &Repository, directory: &SnapshotDirectory) {
	assert_eq!(
		told_list(repository, &directory.file("")),
		told_list(repository, repository.root())
	);
}

#[test]
fn copy_of_the_index_says_what_the_repository_says() {
	for format in ["sha1", "sha256"] {
		let repository = lived_in(format);
		let directory = SnapshotDirectory::new(&repository);
		drop(directory.open_staged(&repository));
		assert_same_answer(&repository, &directory);
		repository.commit_index("three");
		repository.run(&["tag", "v2"]);
		repository.run(&["switch", "--quiet", "--create", "feature"]);
		repository.write("a.txt", "3\n");
		repository.run(&["add", "--all"]);
		drop(directory.open_staged(&repository));
		assert_same_answer(&repository, &directory);
	}
}

#[test]
fn copy_of_another_commit_is_what_a_checkout_of_it_is() {
	let repository = lived_in("sha1");
	repository.commit_index("three");
	let head = repository.head();
	let before = ObjectId::parse(repository.answer(&["rev-parse", "HEAD~1"]).as_bytes()).unwrap();
	let directory = SnapshotDirectory::new(&repository);
	let name = ["rev-parse", "--abbrev-ref", "HEAD"];

	drop(directory.open(&repository, &before));
	assert_eq!(directory.answer(&repository, &name), "HEAD");
	assert_eq!(
		directory.answer(&repository, &["rev-parse", "HEAD"]),
		before.to_string()
	);
	assert_eq!(directory.answer(&repository, &["status", "--porcelain"]), "");

	drop(directory.open(&repository, &head));
	assert_eq!(directory.answer(&repository, &name), "main");
	assert_eq!(directory.answer(&repository, &["status", "--porcelain"]), "");
}

#[test]
fn what_git_writes_in_a_copy_stays_there_and_is_gone_in_the_next() {
	let repository = lived_in("sha1");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open_staged(&repository));
	let before = repository.git_folder_content();
	for writing in WRITING_LIST {
		drop(directory.open_staged(&repository));
		fs::write(directory.file("a.txt"), "tool\n").unwrap();
		directory.run(&repository, writing);
		assert!(repository.git_folder_content() == before, "{writing:?}");
	}
	drop(directory.open_staged(&repository));
	assert_same_answer(&repository, &directory);
}

#[test]
fn no_other_user_reads_the_configuration_of_the_copy() {
	let repository = lived_in("sha1");
	repository.set_mode(".git/config", 0o644);
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open_staged(&repository));
	let metadata = fs::metadata(directory.file(".git/config")).unwrap();
	assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
}

#[test]
fn merge_in_progress_is_one_in_the_copy() {
	let repository = Repository::new();
	repository.write("a.txt", "1");
	repository.commit("one");
	repository.run(&["switch", "--quiet", "--create", "side"]);
	repository.write("b.txt", "1");
	repository.commit("side");
	repository.run(&["switch", "--quiet", "main"]);
	repository.write("a.txt", "2");
	repository.commit("two");
	repository.run(&["merge", "--quiet", "--no-ff", "--no-commit", "side"]);
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open_staged(&repository));
	for question in [["rev-parse", "MERGE_HEAD"], ["status", "--long"]] {
		assert_eq!(
			directory.answer(&repository, &question),
			repository.answer(&question)
		);
	}
}

fn opened_from(repository: &Repository, start: &Path) -> SnapshotDirectory {
	let git = Git::discover(repository.capture(), start).unwrap().unwrap();
	let tree = git.write_index(None).unwrap();
	let directory = SnapshotDirectory::new(repository);
	drop(Snapshot::open(&git, &tree, None, directory.path()).unwrap());
	directory
}

fn assert_same_in(repository: &Repository, start: &Path, question_list: &[&[&str]]) {
	let directory = opened_from(repository, start);
	for question in question_list {
		assert_eq!(
			told(repository, &directory.file(""), question),
			told(repository, start, question),
			"{start:?}"
		);
	}
}

#[test]
fn every_layout_of_a_repository_is_told_as_it_is() {
	let repository = lived_in("sha1");
	repository.commit_index("three");
	let bare = repository.outside("bare");
	let linked = repository.outside("linked");
	let shallow = repository.outside("shallow");
	let table = repository.outside("table");
	let url = format!("file://{root}", root = repository.root().display());
	repository.run(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);
	repository.run_in(
		&bare,
		&["worktree", "add", "--quiet", "-b", "own", linked.to_str().unwrap()],
	);
	repository.run(&["clone", "--quiet", "--depth=1", &url, shallow.to_str().unwrap()]);
	repository.run(&[
		"clone",
		"--quiet",
		"--ref-format=reftable",
		".",
		table.to_str().unwrap(),
	]);
	for start in [&linked, &shallow, &table] {
		fs::write(start.join("new"), "1").unwrap();
		repository.run_in(start, &["add", "new"]);
		assert_same_in(
			&repository,
			start,
			&[
				&["rev-parse", "--abbrev-ref", "HEAD"],
				&["rev-parse", "--is-bare-repository"],
				&["rev-parse", "--is-shallow-repository"],
				&["branch", "--all", "--format=%(HEAD) %(refname)"],
				&["log", "--all", "--format=%H %D"],
				&["log", "--format=%H %D"],
				&["for-each-ref"],
				&["status", "--porcelain", "--branch"],
				&["diff", "--cached", "--name-only"],
			],
		);
	}
}

#[test]
fn repository_without_a_commit_has_none_in_the_copy() {
	let repository = Repository::new();
	repository.write("a.txt", "1");
	repository.run(&["add", "--all"]);
	assert_same_in(
		&repository,
		repository.root(),
		&[
			&["branch", "--show-current"],
			&["for-each-ref"],
			&["status", "--porcelain", "--branch"],
			&["diff", "--cached", "--name-only"],
		],
	);
}

#[test]
fn head_of_another_worktree_is_told_and_its_folder_is_out_of_reach() {
	let repository = lived_in("sha1");
	repository.commit_index("three");
	let linked = repository.outside("linked");
	let name = linked.to_str().unwrap();
	repository.run(&["worktree", "add", "--quiet", "-b", "own", name]);
	repository.run_in(&linked, &["commit", "--quiet", "--allow-empty", "--message", "there"]);
	repository.run_in(&linked, &["checkout", "--quiet", "--detach"]);
	repository.run_in(&linked, &["branch", "--force", "own", "main"]);
	for start in [repository.root(), linked.as_path()] {
		let question_list: [&[&str]; 2] = [&["log", "--all", "--format=%H"], &["branch", "--list"]];
		assert_same_in(&repository, start, &question_list);
		let directory = opened_from(&repository, start);
		let told = directory.answer(&repository, &["worktree", "list", "--porcelain"]);
		for folder in [repository.root(), linked.as_path()] {
			let line = format!("worktree {folder}\n", folder = folder.display());
			assert!(!told.contains(&line), "{told}");
		}
	}
}
