use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::StepEnd;
use finding::Finding;
use setting::{ArgvGroup, ToolFormat};
use verdict::Subject;

use crate::test_support::answer::{exit, killed, printed};
use crate::test_support::format_case::{FormatCase, broken_message, failed_list, file_list, owned};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;
use crate::{FileChange, Reader};

fn upper<'test>() -> ScriptedStep<'test> {
	ScriptedStep::new(|call| printed(call.stdin().to_ascii_uppercase()))
}

#[test]
fn other_output_is_not_formatted_and_the_same_one_passes() {
	let project = Project::new(&[("a.lua", "A\nb\n"), ("b.lua", "B\n")]);

	let rewrite =
		FormatCase::stdin(&["stylua", "-"]).judge(&project, &upper(), &["b.lua", "a.lua"]);

	assert_eq!(failed_list(&rewrite), ["a.lua:2: not formatted"]);
	assert!(rewrite.judgment.failed_list[0].is_proven);
	assert_eq!(rewrite.judgment.passed_list, file_list(&["b.lua"]));
	assert_eq!(
		rewrite.change_list,
		[FileChange {
			content: b"A\nB\n".to_vec(),
			judged: b"A\nb\n".to_vec(),
			path: "a.lua".into(),
		}]
	);
	assert_eq!(project.read("a.lua"), b"A\nb\n");
	assert_eq!(rewrite.judgment.text, "$ stylua -\na.lua:2: not formatted");
}

#[test]
fn nothing_printed_for_a_file_with_content_is_never_a_verdict() {
	let project = Project::new(&[("a.lua", "a\n"), ("blank.lua", "\n\n"), ("empty.lua", "")]);
	let silent = ScriptedStep::new(|_| printed("\n"));
	let case = FormatCase::stdin(&["stylua", "-"]);

	let rewrite = case.judge(&project, &silent, &["a.lua"]);

	assert_eq!(broken_message(&rewrite), "stylua printed nothing for a.lua");
	assert_eq!(rewrite.change_list, []);
	assert_eq!(rewrite.judgment.passed_list, []);
	assert_eq!(
		failed_list(&case.judge(&project, &silent, &["blank.lua", "empty.lua"])),
		["blank.lua:2: not formatted", "empty.lua:1: not formatted"]
	);
}

#[test]
fn refused_file_fails_with_the_words_of_the_tool() {
	let project = Project::new(&[("sub/a.sh", "if\n")]);
	let case = FormatCase::stdin(&["shfmt"]);
	let placed = ScriptedStep::new(|_| exit(1, "<standard input>:3:5: error: \"if\" is open\n"));
	let unplaced = ScriptedStep::new(|_| exit(2, "\nno idea\nsecond\n"));
	let silent = ScriptedStep::new(|_| exit(3, ""));

	let known = case.judge(&project, &placed, &["sub/a.sh"]);
	let unknown = case.judge(&project, &unplaced, &["sub/a.sh"]);
	let nothing = case.judge(&project, &silent, &["sub/a.sh"]);

	assert_eq!(failed_list(&known), ["sub/a.sh:3:5: \"if\" is open"]);
	assert!(known.judgment.failed_list[0].is_proven);
	assert_eq!(known.change_list, []);
	assert_eq!(
		unknown.judgment.failed_list[0].failure.finding_list,
		[Finding::error("no idea").at("sub/a.sh").detailed("second")]
	);
	assert!(!unknown.judgment.failed_list[0].is_proven);
	assert_eq!(failed_list(&nothing), ["sub/a.sh: exit code 3"]);
	assert!(!nothing.judgment.failed_list[0].is_proven);
}

#[test]
fn printed_content_of_a_failed_run_is_never_told_nor_kept() {
	let project = Project::new(&[("a.lua", "secret\n")]);
	let half = ScriptedStep::new(|_| {
		StepEnd::Ran(capture::Captured {
			code: Some(1_i32),
			stderr: b"crashed".to_vec(),
			stdout: b"secr".to_vec(),
		})
	});

	let rewrite = FormatCase::stdin(&["x"]).judge(&project, &half, &["a.lua"]);

	assert_eq!(rewrite.change_list, []);
	assert_eq!(rewrite.judgment.text, "$ x\na.lua: exit code 1\ncrashed");
}

#[test]
fn killed_formatter_gives_no_verdict() {
	let project = Project::new(&[("a.lua", "a\n")]);
	let step = ScriptedStep::new(|_| killed());

	let rewrite = FormatCase::stdin(&["x"]).judge(&project, &step, &["a.lua"]);

	assert_eq!(
		broken_message(&rewrite),
		"x was killed by a signal on a.lua"
	);
	assert_eq!(rewrite.judgment.text, "$ x\nabout to die");
	assert_eq!(rewrite.judgment.failed_list, []);
}

#[test]
fn file_is_named_from_the_folder_the_tool_runs_in() {
	let project = Project::new(&[("sub/deep/a.lua", "A\n")]);
	let top = project.root().to_str().unwrap().to_owned();
	let argv = [
		"x",
		"{file}",
		"--name={root}/{file}",
		"-r={root}",
		"-f={file}",
	];
	let mut case = FormatCase::stdin(&argv);
	case.check.directory = "sub".into();
	let step = upper();
	assert!(
		case.judge(&project, &step, &["sub/deep/a.lua"])
			.judgment
			.passed()
	);
	case.format.beside = true;
	assert!(
		case.judge(&project, &step, &["sub/deep/a.lua"])
			.judgment
			.passed()
	);

	let absolute = format!("--name={top}/sub/deep/a.lua");
	let rooted = format!("-r={top}");
	assert_eq!(
		step.argv_list(),
		[
			["x", "deep/a.lua", &absolute, &rooted, "-f=deep/a.lua"],
			["x", "a.lua", &absolute, &rooted, "-f=a.lua"]
		]
	);
	assert_eq!(
		step.directory_list(),
		[project.root().join("sub"), project.root().join("sub/deep")]
	);
}

#[test]
fn folder_that_exists_only_in_the_judged_tree_falls_back_to_its_parent() {
	let project = Project::new(&[("sub/other", "")]);
	let reader: Reader = Arc::new(|_| Ok(Some(b"A\n".to_vec())));
	let mut case = FormatCase::stdin(&["x", "{file}"]);
	case.format.beside = true;
	let step = upper();

	let rewrite = case.judge_with(
		&project,
		&step,
		&reader,
		&file_list(&["sub/new/deep/a.lua"]),
	);

	assert!(rewrite.judgment.passed());
	assert_eq!(step.directory_list(), [project.root().join("sub")]);
	assert_eq!(step.argv_list(), [["x", "new/deep/a.lua"]]);
}

#[test]
fn name_that_looks_like_an_option_or_is_not_text_reaches_the_tool_whole() {
	let project = Project::new(&[]);
	let odd = Path::new(OsStr::from_bytes(b"\xff \n.lua"));
	for path in [Path::new("-a.lua"), odd] {
		project.write(path, "A\n");
	}
	let subject_list = [Path::new("-a.lua"), odd].map(|path| Subject::File(path.to_path_buf()));
	let step = upper();

	let rewrite = FormatCase::stdin(&["x", "{file}", "--name={file}"]).judge_with(
		&project,
		&step,
		&project.reader(),
		&subject_list,
	);

	assert!(rewrite.judgment.passed());
	let call_list = step.call_list();
	assert_eq!(
		call_list[0].argv(),
		["x", "./-a.lua", "--name=-a.lua"].map(OsStr::new)
	);
	assert_eq!(call_list[1].argv()[1], odd);
}

#[test]
fn longest_folder_gives_the_arguments() {
	let project = Project::new(&[
		("a", "A"),
		("sub/a", "A"),
		("sub/deep/a", "A"),
		("subway/a", "A"),
	]);
	let group = |directory: &str| ArgvGroup {
		argv: owned(&["x", directory]),
		ask_argv: None,
		directory: PathBuf::from(directory),
	};
	let case = FormatCase::new(ToolFormat {
		argv: owned(&["x"]),
		argv_group_list: vec![group("sub"), group("sub/deep")],
		stdin: true,
		..ToolFormat::default()
	});
	let step = upper();

	let rewrite = case.judge(&project, &step, &["a", "sub/a", "sub/deep/a", "subway/a"]);

	assert_eq!(rewrite.judgment.passed_list.len(), 4);
	assert_eq!(
		step.argv_list(),
		[
			vec!["x"],
			vec!["x", "sub"],
			vec!["x", "sub/deep"],
			vec!["x"]
		]
	);
}

#[test]
fn line_ends_and_final_newline_are_compared_as_bytes() {
	let project = Project::new(&[("crlf", "a\r\nb\r\n"), ("open", "a\nb"), ("same", "a\r\n")]);
	let step = ScriptedStep::new(|call| {
		if call.stdin() == b"a\r\n" {
			return printed(call.stdin());
		}
		let text = String::from_utf8_lossy(call.stdin()).replace('\r', "");
		printed(format!("{line}\n", line = text.trim_end()))
	});

	let rewrite = FormatCase::stdin(&["x"]).judge(&project, &step, &["crlf", "open", "same"]);

	assert_eq!(
		failed_list(&rewrite),
		["crlf:1: not formatted", "open:2: not formatted"]
	);
	assert_eq!(rewrite.judgment.passed_list, file_list(&["same"]));
	assert_eq!(rewrite.change_list[0].content, b"a\nb\n");
}

#[test]
fn file_is_formatted_in_the_folder_of_its_configuration() {
	let project = Project::new(&[
		("a.py", "A\n"),
		("one/deep/a.py", "A\n"),
		("two/a.py", "A\n"),
	]);
	let mut case = FormatCase::stdin(&["black", "-"]);
	case.check.folder_set = ["one", "two"].map(PathBuf::from).into();
	case.format.argv_group_list = vec![ArgvGroup {
		argv: owned(&["black", "--config", "{root}/two/p.toml", "-"]),
		ask_argv: None,
		directory: PathBuf::from("two"),
	}];
	let step = upper();

	let rewrite = case.judge(&project, &step, &["a.py", "one/deep/a.py", "two/a.py"]);

	assert_eq!(rewrite.judgment.passed_list.len(), 3);
	let mut directory_list = step.directory_list();
	directory_list.sort();
	assert_eq!(
		directory_list,
		["", "one", "two"].map(|folder| project.root().join(folder))
	);
}
