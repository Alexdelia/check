use std::io::ErrorKind;
use std::path::Path;

use capture::Captured;
use capture::test_support::ScriptedCapture;

use crate::{OpenErrorKind, repository_error};

const QUESTION: [&str; 7] = [
	"git",
	"rev-parse",
	"--show-object-format",
	"--is-inside-work-tree",
	"--git-common-dir",
	"--absolute-git-dir",
	"--show-toplevel",
];

fn told(capture: &ScriptedCapture) -> Option<(OpenErrorKind, String)> {
	repository_error(capture, Path::new("/")).map(|error| (error.kind, error.message))
}

#[test]
fn repository_that_answers_is_no_error() {
	let answer = "sha1\ntrue\n/a/.git\n/a/.git\n/a\n";
	let capture = ScriptedCapture::default().stdout(&QUESTION, answer);
	assert_eq!(told(&capture), None);
}

#[test]
fn each_reason_has_its_kind() {
	let outside = Captured {
		code: Some(128_i32),
		stderr: b"fatal: not a git repository (or any of the parent directories): .git\n".to_vec(),
		..Captured::default()
	};
	assert_eq!(
		told(&ScriptedCapture::default().answer(&QUESTION, outside)),
		Some((OpenErrorKind::Usage, "no git repository here".to_owned()))
	);
	assert_eq!(
		told(&ScriptedCapture::default().failure(&QUESTION, ErrorKind::NotFound)),
		Some((OpenErrorKind::Program, "git is not on the PATH".to_owned()))
	);
	assert_eq!(
		told(&ScriptedCapture::default().code(&QUESTION, 128_i32, "fatal: broken"))
			.map(|told| told.0),
		Some(OpenErrorKind::System)
	);
}
