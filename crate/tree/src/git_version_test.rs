use std::path::Path;

use capture::test_support::ScriptedCapture;

use crate::{GitError, GitVersion, OLDEST_GIT};

const README: &str = include_str!("../../../README.md");
const VERSION: [&str; 2] = ["git", "--version"];

fn installed(answer: &str) -> Option<String> {
	let capture = ScriptedCapture::default().stdout(&VERSION, answer);
	GitVersion::installed(&capture, Path::new("/")).map(|version| version.to_string())
}

fn refusal(answer: &str) -> Option<GitError> {
	let capture = ScriptedCapture::default().stdout(&VERSION, answer);
	GitVersion::refusal(&capture, Path::new("/"))
}

#[test]
fn version_is_read_from_every_known_answer() {
	for (answer, expected) in [
		("git version 2.30.2\n", "2.30"),
		("git version 2.39.5 (Apple Git-154)\n", "2.39"),
		("git version 2.51.0.windows.1\n", "2.51"),
		("git version 3.0.0-rc1\n", "3.0"),
	] {
		assert_eq!(installed(answer).as_deref(), Some(expected), "{answer}");
	}
	for answer in ["", "git version", "git version two.30", "hg version 2.30"] {
		assert_eq!(installed(answer), None, "{answer}");
	}
	assert_eq!(
		GitVersion::installed(&ScriptedCapture::default(), Path::new("/")),
		None
	);
}

#[test]
fn order_is_the_one_of_the_numbers() {
	let version = |answer: &str| {
		let capture = ScriptedCapture::default().stdout(&VERSION, answer);
		GitVersion::installed(&capture, Path::new("/")).unwrap()
	};
	assert!(version("git version 2.9.5") < OLDEST_GIT);
	assert!(version("git version 1.99.0") < OLDEST_GIT);
	assert!(version("git version 3.0.0") > OLDEST_GIT);
	assert_eq!(version(&format!("git version {OLDEST_GIT}.9")), OLDEST_GIT);
}

#[test]
fn oldest_git_of_the_readme_is_the_one_of_the_code() {
	assert!(README.contains(&format!("git {OLDEST_GIT} or newer")));
}

#[test]
fn git_older_than_the_oldest_one_named_is_refused() {
	for (answer, version) in [
		("git version 2.17.1", "2.17"),
		("git version 2.29.2", "2.29"),
	] {
		let error = refusal(answer).unwrap();
		assert_eq!(error.to_string(), format!("git {version} is too old"));
		assert_eq!(
			error.help().unwrap(),
			format!("install git {OLDEST_GIT} or newer")
		);
	}
	for answer in ["git version 2.30.0", "git version 2.55.0", "odd"] {
		assert!(refusal(answer).is_none(), "{answer}");
	}
}
