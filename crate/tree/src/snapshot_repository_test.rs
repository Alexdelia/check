use std::fs;
use std::os::unix::fs::symlink;

use crate::copy_folder::copy_folder;
use crate::snapshot_commit::expected_commit;
use crate::test_support::{Repository, SnapshotDirectory};
use crate::{Git, ObjectFormat, ObjectId, Snapshot};

fn assert_own_repository(
	repository: &Repository,
	directory: &SnapshotDirectory,
	commit: &ObjectId,
) {
	let answer = |argument_list: &[&str]| directory.answer(repository, argument_list);
	let tree = repository.git().tree_id(commit).unwrap();
	let root = copy_folder(directory.path());
	assert_eq!(
		answer(&["rev-parse", "--show-toplevel"]),
		root.to_str().unwrap()
	);
	assert_eq!(answer(&["log", "-1", "--format=%T"]), tree.to_string());
	assert_eq!(answer(&["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
	assert_eq!(answer(&["diff-files"]), "");
	assert_eq!(answer(&["status", "--porcelain", "--ignored"]), "");
	assert_eq!(
		answer(&["ls-files", "--stage"]),
		answer(&[
			"ls-tree",
			"-r",
			"HEAD",
			"--format=%(objectmode) %(objectname) 0%x09%(path)"
		])
	);
	assert_eq!(answer(&["for-each-ref"]), "");
}

fn opened() -> (Repository, SnapshotDirectory, ObjectId) {
	let repository = Repository::new();
	repository.write("folder/file", "1");
	repository.write("other", "1");
	let commit = repository.commit_id("one");
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &commit));
	(repository, directory, commit)
}

#[test]
fn snapshot_is_a_clean_repository_of_its_own() {
	for format in ["sha1", "sha256"] {
		let repository = Repository::with_format(format);
		repository.write(".gitattributes", "*.txt text eol=crlf\n");
		repository.write(".gitignore", "*.log\n");
		repository.write("a.txt", "one\n");
		repository.write("folder/run", "1");
		repository.set_mode("folder/run", 0o755);
		repository.write("tracked.log", "1");
		symlink("nowhere", repository.path("link")).unwrap();
		repository.run(&["add", "--all", "--force"]);
		let module = "1".repeat(if format == "sha1" { 40 } else { 64 });
		repository.run(&[
			"update-index",
			"--add",
			"--cacheinfo",
			&format!("160000,{module},module"),
		]);
		let first = repository.commit_index_id("one");
		repository.write("folder/run", "2");
		repository.run(&["add", "folder/run"]);
		let second = repository.commit_index_id("two");
		let directory = SnapshotDirectory::new(&repository);
		for commit in [&first, &first, &second] {
			drop(directory.open(&repository, commit));
			assert_own_repository(&repository, &directory, commit);
		}
	}
}

#[test]
fn what_a_tool_changed_is_a_change_of_the_repository() {
	let (repository, directory, commit) = opened();
	fs::write(directory.file("other"), "2").unwrap();
	fs::write(directory.file("new"), "2").unwrap();
	assert_eq!(
		directory.answer(&repository, &["diff", "--name-only"]),
		"other"
	);
	assert_eq!(
		directory.answer(&repository, &["ls-files", "--others", "--exclude-standard"]),
		"new"
	);
	directory.run(&repository, &["add", "--all"]);
	drop(directory.open(&repository, &commit));
	assert_own_repository(&repository, &directory, &commit);
}

#[test]
fn same_tree_is_the_same_commit_in_every_snapshot() {
	let (repository, directory, commit) = opened();
	let hostile = repository
		.fresh_capture()
		.inheriting("GIT_CONFIG_GLOBAL", repository.outside("hostile"));
	fs::write(
		repository.outside("hostile"),
		"[i18n]\n\tcommitEncoding = ISO-8859-1\n[commit]\n\tgpgSign = true\n[user]\n\tname = x\n",
	)
	.unwrap();
	let git = Git::discover(&hostile, repository.root()).unwrap().unwrap();
	let other = repository.outside("other-snapshot");
	drop(Snapshot::open(&git, &commit, &other).unwrap());
	let tree = git.tree_id(&commit).unwrap();
	let expected = expected_commit(ObjectFormat::Sha1, &tree).to_string();
	assert_eq!(
		repository.answer_in(&copy_folder(&other), &["rev-parse", "HEAD"]),
		expected
	);
	assert_eq!(
		directory.answer(&repository, &["rev-parse", "HEAD"]),
		expected
	);
	assert_eq!(
		directory.answer(&repository, &["log", "-1", "--format=%at %ct %s"]),
		"1 1 snapshot"
	);
}

#[test]
fn commit_is_made_again_only_when_the_tree_changed() {
	let (repository, directory, first) = opened();
	repository.write("other", "2");
	let second = repository.commit_id("two");
	for (commit, count) in [(&first, 0_usize), (&second, 1), (&second, 0), (&first, 1)] {
		let capture = repository.fresh_capture();
		let git = Git::discover(&capture, repository.root()).unwrap().unwrap();
		let tree = git.tree_id(commit).unwrap();
		drop(Snapshot::open(&git, &tree, directory.path()).unwrap());
		let made = capture
			.call_list()
			.iter()
			.filter(|call| {
				call.argv()
					.iter()
					.any(|argument| *argument == "commit-tree")
			})
			.count();
		assert_eq!(made, count);
		assert_own_repository(&repository, &directory, commit);
	}
}

#[test]
fn nothing_is_written_in_the_repository_of_the_user() {
	let repository = Repository::new();
	repository.write("file", "1");
	let first = repository.commit_id("one");
	repository.write("file", "2");
	let second = repository.commit_id("two");
	let before = repository.git_folder_content();
	let directory = SnapshotDirectory::new(&repository);
	drop(directory.open(&repository, &first));
	drop(directory.open(&repository, &second));
	directory.run(&repository, &["status"]);
	fs::write(directory.file("file"), "3").unwrap();
	directory.run(
		&repository,
		&["commit", "--quiet", "--all", "--message", "tool"],
	);
	assert_eq!(repository.git_folder_content(), before);
}

#[test]
fn configuration_that_filled_the_snapshot_is_the_one_of_its_repository() {
	let (repository, directory, _) = opened();
	let hostile = repository.outside("hostile");
	fs::write(
		&hostile,
		"[core]\n\tbare = true\n\tautocrlf = true\n\teol = crlf\n\tfileMode = false\n\tfsmonitor = true\n\
		 \tsymlinks = false\n\tattributesFile = /nowhere\n",
	)
	.unwrap();
	let capture = repository
		.fresh_capture()
		.inheriting("GIT_CONFIG_GLOBAL", hostile);
	let git = Git::discover(&capture, &copy_folder(directory.path()))
		.unwrap()
		.unwrap();
	for (key, value) in [
		("core.bare", "false"),
		("core.autocrlf", "false"),
		("core.eol", "lf"),
		("core.fileMode", "true"),
		("core.fsmonitor", ""),
		("core.symlinks", "true"),
		("core.attributesFile", "/dev/null"),
	] {
		assert_eq!(git.call(&["config", "--get", key]).unwrap().text(), value);
	}
}

#[test]
fn reference_format_of_the_user_is_not_the_one_of_the_snapshot() {
	let repository = Repository::new();
	repository.write("file", "1");
	let commit = repository.commit_id("one");
	let config = repository.outside("config");
	fs::write(&config, "[init]\n\tdefaultRefFormat = reftable\n").unwrap();
	let capture = repository
		.fresh_capture()
		.inheriting("GIT_CONFIG_GLOBAL", config)
		.inheriting("GIT_DEFAULT_REF_FORMAT", "reftable");
	let git = Git::discover(&capture, repository.root()).unwrap().unwrap();
	let directory = SnapshotDirectory::new(&repository);
	drop(Snapshot::open(&git, &commit, directory.path()).unwrap());
	assert!(!directory.file(".git/reftable").exists());
	assert_own_repository(&repository, &directory, &commit);
}

#[test]
fn template_of_the_user_gives_no_hook() {
	let repository = Repository::new();
	repository.write("file", "1");
	let commit = repository.commit_id("one");
	let template = repository.outside("template");
	fs::create_dir_all(template.join("hooks")).unwrap();
	fs::write(template.join("hooks/pre-commit"), "exit 1\n").unwrap();
	let capture = repository
		.fresh_capture()
		.inheriting("GIT_TEMPLATE_DIR", &template);
	let git = Git::discover(&capture, repository.root()).unwrap().unwrap();
	let directory = SnapshotDirectory::new(&repository);
	drop(Snapshot::open(&git, &commit, directory.path()).unwrap());
	assert!(!directory.file(".git/hooks").exists());
}

#[test]
fn repository_at_an_unusual_path_is_still_found() {
	let repository = Repository::new();
	repository.write("file", "1");
	let commit = repository.commit_id("one");
	let unusual = repository.outside("new\nline \"quoted\" \\ back");
	repository.run(&["clone", "--quiet", ".", unusual.to_str().unwrap()]);
	let git = Git::discover(repository.capture(), &unusual)
		.unwrap()
		.unwrap();
	let directory = SnapshotDirectory::new(&repository);
	drop(Snapshot::open(&git, &commit, directory.path()).unwrap());
	assert_own_repository(&repository, &directory, &commit);
	assert_eq!(directory.answer(&repository, &["show", "HEAD:file"]), "1");
}
