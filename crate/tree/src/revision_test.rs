use capture::Captured;
use capture::test_support::ScriptedCapture;

use crate::test_support::{Repository, file, steady_answer, tree_of};
use crate::{Git, ObjectFormat};

fn answering(command: &[&str], captured: Captured) -> ScriptedCapture {
	steady_answer(
		ScriptedCapture::default(),
		&["--git-dir=/g"],
		&[],
		command,
		captured,
	)
}

fn scripted(capture: &ScriptedCapture) -> Git<'_> {
	Git::new(capture, ObjectFormat::Sha1, "/g".into(), "/g".into(), None)
}

#[test]
fn head_is_none_before_the_first_commit() {
	let repository = Repository::new();
	let git = repository.git();
	assert_eq!(git.head().unwrap(), None);
	assert_eq!(git.branch().unwrap().as_deref(), Some("main"));
	let first = repository.commit_id("one");
	assert_eq!(git.head().unwrap(), Some(first));
}

#[test]
fn branch_is_none_when_detached_and_whole_when_nested() {
	let repository = Repository::new();
	repository.commit("one");
	repository.run(&["switch", "--quiet", "--create", "feat/deep/name"]);
	let git = repository.git();
	assert_eq!(git.branch().unwrap().as_deref(), Some("feat/deep/name"));
	repository.run(&["switch", "--quiet", "--detach"]);
	assert_eq!(git.branch().unwrap(), None);
}

#[test]
fn commit_peels_a_tag_and_is_none_when_unknown() {
	let repository = Repository::new();
	repository.write("file", "1");
	let head = repository.commit_id("one");
	repository.run(&["tag", "--annotate", "--message", "tag", "v1"]);
	let git = repository.git();
	assert_eq!(git.commit("v1").unwrap(), Some(head));
	assert_eq!(git.commit(&head.to_string()).unwrap(), Some(head));
	let zero = "0".repeat(40);
	for unknown in ["gone", "", "--all", "HEAD:file", "HEAD~5", "a b", &zero] {
		assert_eq!(git.commit(unknown).unwrap(), None, "{unknown}");
	}
}

#[test]
fn tree_id_names_the_tree_of_a_commit() {
	let repository = Repository::new();
	repository.write("file", "1");
	let head = repository.commit_id("one");
	let git = repository.git();
	let tree = git.tree_id(&head).unwrap();
	assert_eq!(
		git.commit_tree(&tree).unwrap(),
		tree_of(&[("file", file("1"))])
	);
	let unknown = file("not an object").id;
	assert!(
		git.tree_id(&unknown)
			.unwrap_err()
			.to_string()
			.contains("fatal: ")
	);
}

#[test]
fn output_that_is_no_id_is_an_error() {
	let capture = answering(
		&[
			"rev-parse",
			"--verify",
			"--quiet",
			"--end-of-options",
			"HEAD^{commit}",
		],
		Captured {
			code: Some(0_i32),
			stdout: b"garbage".to_vec(),
			..Captured::default()
		},
	);
	let error = scripted(&capture).head().unwrap_err().to_string();
	assert!(error.ends_with("printed an unexpected answer"), "{error}");
}

#[test]
fn failure_other_than_no_answer_is_an_error() {
	let capture = answering(
		&["symbolic-ref", "--quiet", "HEAD"],
		Captured {
			code: Some(128_i32),
			stderr: b"fatal: broken".to_vec(),
			..Captured::default()
		},
	);
	let error = scripted(&capture).branch().unwrap_err().to_string();
	assert_eq!(
		error,
		"`git symbolic-ref --quiet HEAD` failed: fatal: broken"
	);
}
