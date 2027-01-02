use std::ffi::OsString;
use std::io::ErrorKind;
use std::sync::Arc;

use capture::{CallEnv, Captured, StepEnd};
use proptest::collection::vec;
use proptest::prelude::ProptestConfig;
use proptest::proptest;
use verdict::{JudgeEnd, JudgeProgress, Subject};

use crate::test_support::answer::{exit, printed, rewritten};
use crate::test_support::format_case::{FormatCase, broken_message, failed_list, file_list};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;
use crate::{Applied, Reader};

const NAME_LIST: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];

fn both_mode() -> [FormatCase; 2] {
	[FormatCase::copy(&["x"]), FormatCase::stdin(&["x"])]
}

fn sample() -> Project {
	Project::new(&NAME_LIST.map(|name| (name, "a\n")))
}

fn sorted(content: &[u8]) -> Vec<u8> {
	let text = content.strip_suffix(b"\n").unwrap_or(content);
	if content.is_empty() {
		return Vec::new();
	}
	let mut line_list: Vec<&[u8]> = text.split(|byte| *byte == b'\n').collect();
	line_list.sort_unstable();
	[line_list.join(&b'\n'), b"\n".to_vec()].concat()
}

fn sorting<'test>() -> ScriptedStep<'test> {
	ScriptedStep::new(|call| {
		if call.argv().len() == 1 {
			printed(sorted(call.stdin()))
		} else {
			rewritten(call, sorted)
		}
	})
}

#[test]
fn environment_is_only_the_given_one_and_labels_count_the_processes() {
	for mut case in both_mode() {
		case.env_list = vec![("HOME".into(), "/nowhere".into())];
		let step = sorting();

		let rewrite = case.judge(&sample(), &step, &["a", "b", "c", "d", "e"]);

		assert!(rewrite.judgment.passed());
		let expected: Vec<String> = (1..=step.count())
			.map(|number| match number {
				1 => "sample".to_owned(),
				_ => format!("sample.{number}"),
			})
			.collect();
		assert!(step.count() > 1);
		assert_eq!(step.label_list(), expected);
		for call in step.call_list() {
			assert!(!call.inherits_env());
			assert_eq!(
				call.env_list(),
				[CallEnv {
					name: "HOME".into(),
					value: Some(OsString::from("/nowhere")),
				}]
			);
		}
	}
}

#[test]
fn program_that_cannot_start_is_named_as_missing() {
	for case in both_mode() {
		let step = ScriptedStep::new(|_| StepEnd::NotStarted("no such file".to_owned()));

		let rewrite = case.judge(&sample(), &step, &NAME_LIST);

		assert_eq!(broken_message(&rewrite), "cannot start x: no such file");
		let JudgeEnd::Broken(breakage) = &rewrite.judgment.end else {
			panic!("not broken");
		};
		assert_eq!(breakage.missing_program.as_deref(), Some("x"));
		assert_eq!(rewrite.judgment.passed_list, []);
		assert_eq!(rewrite.judgment.failed_list, []);
	}
}

#[test]
fn nothing_starts_after_a_stop_or_the_time_limit() {
	for case in both_mode() {
		for (end, expected, text) in [
			(StepEnd::Stopped, JudgeEnd::Stopped, "$ x"),
			(
				StepEnd::TimedOut(Captured {
					code: None,
					stderr: b"slow".to_vec(),
					stdout: b"a".to_vec(),
				}),
				JudgeEnd::TimedOut,
				"$ x\nslow",
			),
		] {
			assert_eq!(case.permit.forget_permits(3), 3);
			let step = ScriptedStep::new(|_| end.clone());

			let rewrite = case.judge(&sample(), &step, &NAME_LIST);

			assert_eq!(rewrite.judgment.end, expected);
			assert_eq!(step.count(), 1);
			assert_eq!(rewrite.judgment.text.replace(" {file}", ""), text);
			assert_eq!(rewrite.judgment.passed_list, []);
			case.permit.add_permits(3);
		}
	}
}

#[test]
fn closed_permits_stop_the_run() {
	for case in both_mode() {
		case.permit.close();
		let step = sorting();

		let rewrite = case.judge(&sample(), &step, &["a"]);

		assert_eq!(rewrite.judgment.end, JudgeEnd::Stopped);
		assert_eq!(step.count(), 0);
	}
}

#[test]
fn each_process_holds_1_permit() {
	for case in both_mode() {
		assert_eq!(case.permit.forget_permits(2), 2);
		let step = sorting();

		let rewrite = case.judge(&sample(), &step, &NAME_LIST);

		assert!(rewrite.judgment.passed());
		assert!(step.most_running() <= 2);
		assert!(case.format.stdin <= (step.most_running() == 2));
		assert_eq!(case.permit.available_permits(), 2);
	}
}

#[test]
fn progress_counts_files_up_to_the_total() {
	for case in both_mode() {
		let project = sample();
		project.write("h", "b\na\n");

		let rewrite = case.judge(&project, &sorting(), &NAME_LIST);

		assert_eq!(failed_list(&rewrite), ["h:1: not formatted"]);
		assert_eq!(
			case.progress_list.borrow().last(),
			Some(&JudgeProgress {
				done: 8,
				failed: 1,
				kept: 8,
				total: 8,
			})
		);
	}
}

#[test]
fn file_without_content_to_judge_breaks_the_check() {
	let reader: Reader = Arc::new(|path| match path.to_str() {
		Some("gone") => Ok(None),
		Some("locked") => Err(ErrorKind::PermissionDenied.into()),
		_ => Ok(Some(b"a\n".to_vec())),
	});
	for case in both_mode() {
		for (path, message) in [
			("gone", "cannot read gone: it is not in the judged files"),
			("locked", "cannot read locked: permission denied"),
		] {
			let step = sorting();

			let rewrite = case.judge_with(&sample(), &step, &reader, &file_list(&["a", path]));

			assert_eq!(broken_message(&rewrite), message);
			assert_eq!(step.count(), 0);
		}
	}
}

#[test]
fn folder_or_project_is_no_subject_of_a_formatter() {
	for case in both_mode() {
		for (subject, message) in [
			(Subject::Project, "x formats files, not a project"),
			(Subject::Directory("sub".into()), "x formats files, not sub"),
		] {
			let project = sample();
			let rewrite = case.judge_with(&project, &sorting(), &project.reader(), &[subject]);
			assert_eq!(broken_message(&rewrite), message);
		}
	}
}

#[test]
fn file_asked_twice_is_judged_once_and_no_file_is_no_work() {
	for case in both_mode() {
		let step = sorting();

		let twice = case.judge(&sample(), &step, &["a", "a"]);
		let none = case.judge(&sample(), &step, &[]);

		assert_eq!(twice.judgment.passed_list, file_list(&["a"]));
		assert_eq!(step.count(), 1);
		assert!(none.judgment.passed());
		assert_eq!(none.judgment.text, "");
	}
}

#[test]
fn argument_is_quoted_in_the_told_command() {
	let case = FormatCase::stdin(&["x", "a b", "it's", "", "{root}/c", "--f={file}"]);
	let project = sample();
	let step = ScriptedStep::new(|_| exit(1, ""));

	let rewrite = case.judge(&project, &step, &["a"]);

	assert_eq!(
		rewrite.judgment.text,
		format!(
			"$ x 'a b' 'it'\\''s' '' {root}/c --f={{file}}\na: exit code 1",
			root = project.root().display()
		)
	);
}

#[test]
fn second_formatter_of_a_file_does_not_undo_the_first_one() {
	let project = Project::new(&[("a", "b\na\n")]);
	let sorted = FormatCase::stdin(&["x"]).judge(&project, &sorting(), &["a"]);
	let upper = ScriptedStep::new(|call| printed(call.stdin().to_ascii_uppercase()));
	let raised = FormatCase::stdin(&["y"]).judge(&project, &upper, &["a"]);

	assert_eq!(
		sorted.change_list[0].apply(project.place()).unwrap(),
		Applied::Written
	);
	assert_eq!(
		raised.change_list[0].apply(project.place()).unwrap(),
		Applied::Moved
	);
	assert_eq!(project.read("a"), b"a\nb\n");
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(8))]

	#[test]
	fn applied_result_of_an_idempotent_formatter_passes(
		content_list in vec("[a-c \r\n]{0,12}", 1..6)
	) {
		for case in both_mode() {
			let project = Project::new(&[]);
			let path_list = &NAME_LIST[..content_list.len()];
			for (name, content) in path_list.iter().zip(&content_list) {
				project.write(name, content);
			}
			let step = sorting();

			let first = case.judge(&project, &step, path_list);
			assert_eq!(first.judgment.end, JudgeEnd::Judged);
			assert_eq!(first.change_list.len(), first.judgment.failed_list.len());
			for change in &first.change_list {
				assert_eq!(change.apply(project.place()).unwrap(), Applied::Written);
			}
			let second = case.judge(&project, &step, path_list);

			assert!(second.judgment.passed());
			assert_eq!(second.judgment.passed_list, file_list(path_list));
			for (name, content) in path_list.iter().zip(&content_list) {
				assert_eq!(project.read(name), sorted(content.as_bytes()));
			}
		}
	}
}
