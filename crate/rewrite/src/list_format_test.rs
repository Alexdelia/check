use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::Arc;

use capture::{Call, Captured, StepEnd};
use setting::{ArgvGroup, ToolFormat};
use verdict::Subject;

use crate::Reader;
use crate::test_support::answer::{copy_list, exit, printed};
use crate::test_support::format_case::{FormatCase, failed_list, file_list, owned};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;

const COUNT: usize = 65;

struct Many {
	name_list: Vec<String>,
	project: Project,
}

impl Many {
	fn new(count: usize) -> Self {
		let name_list: Vec<String> = (0..count)
			.map(|number| format!("f{number:02}.rs"))
			.collect();
		let project = Project::new(&[]);
		for name in &name_list {
			project.write(name, "A\n");
		}
		Self { name_list, project }
	}

	fn path_list(&self) -> Vec<&str> {
		self.name_list.iter().map(String::as_str).collect()
	}
}

fn case() -> FormatCase {
	FormatCase::new(ToolFormat {
		argv: owned(&["fmt"]),
		list_argv: Some(owned(&["list"])),
		stdin: true,
		..ToolFormat::default()
	})
}

fn formatted_count(step: &ScriptedStep<'_>) -> usize {
	step.argv_list()
		.iter()
		.filter(|argv| argv[0] == "fmt")
		.count()
}

fn is_list(call: &Call) -> bool {
	call.argv()[0] == "list"
}

fn named(code: i32, name_list: &[String]) -> StepEnd {
	StepEnd::Ran(Captured {
		code: Some(code),
		stderr: Vec::new(),
		stdout: name_list.join("\n").into_bytes(),
	})
}

fn upper(call: &Call) -> StepEnd {
	printed(call.stdin().to_ascii_uppercase())
}

fn unformatted_in(call: &Call, name_list: &[&str]) -> Vec<String> {
	copy_list(call)
		.iter()
		.filter(|place| name_list.iter().any(|name| place.ends_with(name)))
		.map(|place| place.display().to_string())
		.collect()
}

#[test]
fn only_the_files_named_by_the_list_are_formatted_one_by_one() {
	let many = Many::new(COUNT);
	many.project.write("f03.rs", "a\n");
	let step = ScriptedStep::new(|call| {
		if !is_list(call) {
			return upper(call);
		}
		let found = unformatted_in(call, &["f03.rs"]);
		named(i32::from(!found.is_empty()), &found)
	});

	let rewrite = case().judge(&many.project, &step, &many.path_list());

	assert_eq!(failed_list(&rewrite), ["f03.rs:1: not formatted"]);
	assert_eq!(rewrite.judgment.passed_list.len(), COUNT - 1);
	assert_eq!(formatted_count(&step), 1);
}

#[test]
fn few_files_are_not_listed_first() {
	let many = Many::new(COUNT - 1);
	let step = ScriptedStep::new(upper);

	let rewrite = case().judge(&many.project, &step, &many.path_list());

	assert!(rewrite.judgment.passed());
	assert_eq!(formatted_count(&step), COUNT - 1);
	assert_eq!(step.count(), COUNT - 1);
}

#[test]
fn file_the_list_refuses_without_naming_it_never_passes() {
	let many = Many::new(COUNT);
	many.project.write("f01.rs", "a\n");
	many.project.write("f02.rs", "broken\n");
	let step = ScriptedStep::new(|call| {
		if is_list(call) {
			let found = unformatted_in(call, &["f01.rs"]);
			let has_broken = !unformatted_in(call, &["f02.rs"]).is_empty();
			return named(i32::from(has_broken || !found.is_empty()), &found);
		}
		if call.stdin().starts_with(b"broken") {
			exit(1, "syntax")
		} else {
			upper(call)
		}
	});

	let rewrite = case().judge(&many.project, &step, &many.path_list());

	assert_eq!(
		failed_list(&rewrite),
		["f01.rs:1: not formatted", "f02.rs: syntax"]
	);
	assert_eq!(rewrite.judgment.passed_list.len(), COUNT - 2);
}

#[test]
fn words_that_are_no_judged_file_prove_nothing() {
	let many = Many::new(COUNT);
	let step = ScriptedStep::new(|call| {
		if is_list(call) {
			printed("warning: f01.rs was skipped\n")
		} else {
			upper(call)
		}
	});

	let rewrite = case().judge(&many.project, &step, &many.path_list());

	assert!(rewrite.judgment.passed());
	assert_eq!(formatted_count(&step), COUNT);
}

#[test]
fn list_reads_the_disk_so_other_judged_content_is_not_listed() {
	let many = Many::new(COUNT);
	let disk = many.project.reader();
	let reader: Reader = Arc::new(move |path| {
		if path == Path::new("f64.rs") {
			Ok(Some(b"staged\n".to_vec()))
		} else {
			disk(path)
		}
	});
	let step = ScriptedStep::new(|call| {
		assert!(!is_list(call));
		upper(call)
	});

	let rewrite = case().judge_with(&many.project, &step, &reader, &file_list(&many.path_list()));

	assert_eq!(failed_list(&rewrite), ["f64.rs:1: not formatted"]);
}

#[test]
fn file_edited_while_the_list_runs_does_not_pass_from_it() {
	let many = Many::new(COUNT);
	many.project.write("f05.rs", "a\n");
	let step = ScriptedStep::new(|call| {
		if is_list(call) {
			many.project.write("f05.rs", "A\n");
			return exit(0, "");
		}
		upper(call)
	});

	let rewrite = case().judge(&many.project, &step, &many.path_list());

	assert_eq!(failed_list(&rewrite), ["f05.rs:1: not formatted"]);
}

#[test]
fn file_with_other_arguments_or_a_newline_in_its_name_is_not_listed() {
	let many = Many::new(COUNT);
	let split_name = Path::new(OsStr::from_bytes(b"f00.rs\nf01.rs"));
	many.project.write(split_name, "a\n");
	many.project.write("old/a.rs", "A\n");
	let mut case = case();
	case.format.argv_group_list = vec![ArgvGroup {
		argv: owned(&["fmt", "--old"]),
		ask_argv: None,
		directory: "old".into(),
	}];
	let mut subject_list = file_list(&many.path_list());
	subject_list.push(Subject::File(split_name.to_path_buf()));
	subject_list.push(Subject::File("old/a.rs".into()));
	let step = ScriptedStep::new(|call| {
		if is_list(call) {
			exit(0, "")
		} else {
			upper(call)
		}
	});

	let rewrite = case.judge_with(&many.project, &step, &many.project.reader(), &subject_list);

	assert_eq!(rewrite.judgment.failed_list.len(), 1);
	assert_eq!(rewrite.change_list[0].path, split_name);
	let single_set: BTreeSet<Vec<String>> = step
		.argv_list()
		.into_iter()
		.filter(|argv| argv[0] == "fmt")
		.collect();
	assert_eq!(
		single_set,
		BTreeSet::from([owned(&["fmt"]), owned(&["fmt", "--old"])])
	);
}
