use std::sync::Arc;

use capture::{Call, StepEnd};
use setting::{ArgvGroup, ToolFormat};

use crate::Reader;
use crate::test_support::answer::{exit, printed};
use crate::test_support::format_case::{FormatCase, failed_list, file_list, owned};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;

fn case() -> FormatCase {
	FormatCase::new(ToolFormat {
		argv: owned(&["fmt"]),
		argv_group_list: vec![ArgvGroup {
			argv: owned(&["fmt", "--old"]),
			ask_argv: Some(owned(&["ask", "--old"])),
			directory: "old".into(),
		}],
		ask_argv: Some(owned(&["ask"])),
		stdin: true,
		..ToolFormat::default()
	})
}

fn answered(call: &Call) -> StepEnd {
	let argv = call.argv();
	let named = argv.last().unwrap().to_string_lossy();
	if argv[0] == "fmt" {
		return if call.stdin().starts_with(b"broken") {
			exit(1, "syntax")
		} else {
			printed(call.stdin().to_ascii_uppercase())
		};
	}
	if named.ends_with("ignored.rs") {
		exit(0, "")
	} else if named.ends_with("child.rs") {
		printed("/else/where.rs\n")
	} else {
		exit(1, "")
	}
}

#[test]
fn file_the_tool_leaves_out_passes() {
	let project = Project::new(&[
		("a.rs", "a\n"),
		("broken.rs", "broken\n"),
		("broken_ignored.rs", "broken\n"),
		("child.rs", "a\n"),
		("good.rs", "A\n"),
		("ignored.rs", "a\n"),
		("old/ignored.rs", "a\n"),
	]);
	let step = ScriptedStep::new(answered);

	let rewrite = case().judge(
		&project,
		&step,
		&[
			"a.rs",
			"broken.rs",
			"broken_ignored.rs",
			"child.rs",
			"good.rs",
			"ignored.rs",
			"old/ignored.rs",
		],
	);

	assert_eq!(
		failed_list(&rewrite),
		[
			"a.rs:1: not formatted",
			"broken.rs: syntax",
			"child.rs:1: not formatted"
		]
	);
	assert_eq!(rewrite.change_list.len(), 2);
	let asked_list: Vec<Vec<String>> = step
		.argv_list()
		.into_iter()
		.filter(|argv| argv[0] == "ask")
		.collect();
	assert_eq!(asked_list.len(), 6);
	assert_eq!(
		asked_list
			.iter()
			.filter(|argv| argv.contains(&"--old".to_owned()))
			.count(),
		1
	);
}

#[test]
fn answer_about_the_disk_counts_only_for_the_same_content() {
	let project = Project::new(&[("ignored.rs", "A\n")]);
	let reader: Reader = Arc::new(|_| Ok(Some(b"a\n".to_vec())));
	let step = ScriptedStep::new(answered);

	let rewrite = case().judge_with(&project, &step, &reader, &file_list(&["ignored.rs"]));

	assert_eq!(failed_list(&rewrite), ["ignored.rs:1: not formatted"]);
}
