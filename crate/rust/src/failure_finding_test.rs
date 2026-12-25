use std::fs;

use finding::Finding;
use tempfile::TempDir;

use crate::failure_cause::FailureCause;
use crate::failure_finding::{ProjectFolder, failure_finding};
use crate::test_event::FailedTest;

fn found(output: &str, reason: Option<&str>, cause: Option<&FailureCause>) -> Finding {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	fs::create_dir_all(root.join("part/src")).unwrap();
	fs::write(root.join("part/src/lib.rs"), "").unwrap();
	failure_finding(
		&FailedTest {
			name: "t::bad".to_owned(),
			output: output.replace("ROOT", &root.to_string_lossy()),
			reason: reason.map(str::to_owned),
			second: 1.25,
		},
		"one",
		cause,
		ProjectFolder {
			root,
			workspace: &root.join("part"),
		},
	)
}

fn plain(message: &str) -> Finding {
	Finding::error(message).coded("one")
}

#[test]
fn panic_inside_of_the_project_is_located_from_the_root() {
	for path in ["src/lib.rs", "ROOT/part/src/lib.rs"] {
		assert_eq!(
			found(
				&format!(
					"thread 't::bad' (1) panicked at {path}:7:9:\nfirst\n  left: 1\n right: 2\n"
				),
				None,
				Some(&FailureCause::Exit)
			),
			plain("t::bad: first")
				.at("part/src/lib.rs")
				.line(7)
				.column(9)
				.detailed("left: 1\nright: 2")
		);
	}
}

#[test]
fn panic_outside_of_the_project_has_no_place() {
	for path in ["src/gone.rs", "/rustc/lib.rs"] {
		assert_eq!(
			found(
				&format!("thread 't::bad' (1) panicked at {path}:7:9:\nfirst\n"),
				None,
				None
			),
			plain("t::bad: first")
		);
	}
}

#[test]
fn snapshot_place_has_no_column() {
	let output = "Source: src/lib.rs:3\nthread 't::bad' (1) panicked at /insta.rs:1:2:\nchanged\n";
	assert_eq!(
		found(output, None, None),
		plain("t::bad: changed").at("part/src/lib.rs").line(3)
	);
}

#[test]
fn message_says_how_a_test_without_a_panic_ended() {
	let abort = FailureCause::Other("process aborted with signal 6 (SIGABRT)".to_owned());
	for (reason, cause, expected) in [
		(
			None,
			Some(&FailureCause::TimeOut),
			"t::bad: timed out after 1.2 s",
		),
		(
			None,
			Some(&abort),
			"t::bad: process aborted with signal 6 (SIGABRT)",
		),
		(None, Some(&FailureCause::Exit), "t::bad: failed"),
		(None, None, "t::bad: failed"),
		(
			Some("time limit exceeded"),
			None,
			"t::bad: time limit exceeded",
		),
	] {
		assert_eq!(found("", reason, cause), plain(expected));
	}
	assert_eq!(
		found(
			"thread 't::bad' (1) panicked at x:1:2:\nfirst\n",
			None,
			Some(&abort)
		),
		plain("t::bad: first; process aborted with signal 6 (SIGABRT)")
	);
}

#[test]
fn detail_is_6_short_lines() {
	let long = "x".repeat(300);
	let line_list = format!("{long}\n").repeat(8);
	let finding = found(
		&format!("thread 't::bad' (1) panicked at x:1:2:\nfirst\n{line_list}"),
		None,
		None,
	);
	let detail = finding.detail.unwrap();
	assert_eq!(detail.lines().count(), 6);
	assert_eq!(
		detail.lines().next(),
		Some(format!("{head}...", head = "x".repeat(200)).as_str())
	);
}
