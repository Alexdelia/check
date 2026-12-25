use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use capture::Call;
use proptest::collection::btree_set;
use proptest::prelude::ProptestConfig;
use proptest::proptest;
use verdict::Subject;

use crate::test_support::answer::{copy_list, exit, killed, rewritten};
use crate::test_support::format_case::{FormatCase, broken_message, failed_list, file_list};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;

type Act = fn(&Path);

fn holds_bad(call: &Call) -> bool {
	copy_list(call)
		.iter()
		.any(|place| fs::read(place).unwrap().starts_with(b"bad"))
}

fn upper<'test>() -> ScriptedStep<'test> {
	ScriptedStep::new(|call| rewritten(call, <[u8]>::to_ascii_uppercase))
}

#[test]
fn copy_is_compared_and_the_project_is_never_written() {
	let project = Project::new(&[("a.sh", "A\n"), ("sub/b.sh", "B\nb\n")]);
	let step = upper();

	let rewrite =
		FormatCase::copy(&["shfmt", "--write"]).judge(&project, &step, &["a.sh", "sub/b.sh"]);

	assert_eq!(failed_list(&rewrite), ["sub/b.sh:2: not formatted"]);
	assert_eq!(rewrite.change_list[0].content, b"B\nB\n");
	assert_eq!(rewrite.judgment.passed_list, file_list(&["a.sh"]));
	assert_eq!(project.read("sub/b.sh"), b"B\nb\n");
	assert_eq!(step.argv_list(), [["shfmt", "--write", "a.sh", "sub/b.sh"]]);
	assert_eq!(
		rewrite.judgment.text,
		"$ shfmt --write {file}\nsub/b.sh:2: not formatted"
	);
	assert_eq!(project.scratch_count(), 0);
}

#[test]
fn file_the_tool_refuses_fails_alone_whatever_its_batch() {
	let project = Project::new(&[
		("a", "A"),
		("b", "bad"),
		("c", "c"),
		("d", "D"),
		("e", "bad too"),
	]);
	let step = ScriptedStep::new(|call| {
		if holds_bad(call) {
			for place in copy_list(call) {
				fs::write(place, "half").unwrap();
			}
			let named = copy_list(call)[0].display().to_string();
			return exit(1, &format!("{named}: broken syntax"));
		}
		rewritten(call, <[u8]>::to_ascii_uppercase)
	});

	let rewrite = FormatCase::copy(&["x"]).judge(&project, &step, &["a", "b", "c", "d", "e"]);

	let shown = project.root().display();
	assert_eq!(
		failed_list(&rewrite),
		[
			format!("b: {shown}/b: broken syntax"),
			"c:1: not formatted".to_owned(),
			format!("e: {shown}/e: broken syntax"),
		]
	);
	assert_eq!(rewrite.change_list.len(), 1);
	assert_eq!(rewrite.change_list[0].content, b"C");
	assert_eq!(rewrite.judgment.passed_list, file_list(&["a", "d"]));
	assert_eq!(project.scratch_count(), 0);
}

#[test]
fn copy_that_is_emptied_removed_or_no_file_any_more_gives_no_verdict() {
	let project = Project::new(&[("a.sh", "a\n")]);
	let case = FormatCase::copy(&["shfmt"]);
	let act_list: [(Act, &str); 5] = [
		(
			|place| fs::write(place, "\n").unwrap(),
			"shfmt emptied a.sh",
		),
		(
			|place| fs::remove_file(place).unwrap(),
			"shfmt removed a.sh",
		),
		(
			|place| {
				fs::remove_file(place).unwrap();
				fs::create_dir_all(place).unwrap();
			},
			"shfmt removed a.sh",
		),
		(
			|place| {
				fs::remove_file(place).unwrap();
				symlink("/etc/passwd", place).unwrap();
			},
			"shfmt removed a.sh",
		),
		(
			|place| fs::set_permissions(place, Permissions::from_mode(0o0)).unwrap(),
			"cannot read what shfmt made of a.sh: Permission denied (os error 13)",
		),
	];
	for (act, message) in act_list {
		let step = ScriptedStep::new(|call| {
			act(&copy_list(call)[0]);
			exit(0, "")
		});

		let rewrite = case.judge(&project, &step, &["a.sh"]);

		assert_eq!(broken_message(&rewrite), message);
		assert_eq!(rewrite.change_list, []);
		assert_eq!(rewrite.judgment.passed_list, []);
		assert_eq!(project.read("a.sh"), b"a\n");
		assert_eq!(project.scratch_count(), 0);
	}
}

#[test]
fn unchanged_copy_whose_encoding_the_tool_could_not_read_fails() {
	let project = Project::new(&[("a", "A\n")]);
	project.write("b", b"\xff\n");
	let subject_list = file_list(&["a", "b"]);
	let words = "b fs/io\n  x stream did not contain valid UTF-8\n";
	let told = ScriptedStep::new(|_| exit(0, words));
	let silent = ScriptedStep::new(|_| exit(0, "1 file is fine\n"));
	let case = FormatCase::copy(&["biome"]);

	let refused = case.judge_with(&project, &told, &project.reader(), &subject_list);
	let accepted = case.judge_with(&project, &silent, &project.reader(), &subject_list);

	assert_eq!(
		failed_list(&refused),
		["b: x stream did not contain valid UTF-8"]
	);
	assert!(!refused.judgment.failed_list[0].is_proven);
	assert_eq!(refused.judgment.passed_list, file_list(&["a"]));
	assert!(accepted.judgment.passed());
}

#[test]
fn killed_formatter_gives_no_verdict_and_no_change() {
	let project = Project::new(&[("a", "a\n")]);
	let step = ScriptedStep::new(|call| {
		fs::write(&copy_list(call)[0], "ha").unwrap();
		killed()
	});

	let rewrite = FormatCase::copy(&["x"]).judge(&project, &step, &["a"]);

	assert_eq!(broken_message(&rewrite), "x was killed by a signal on a");
	assert_eq!(rewrite.change_list, []);
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(8))]

	#[test]
	fn exactly_the_refused_files_fail(bad_set in btree_set(0_usize..20, 0..20)) {
		let name_list: Vec<String> = (0_u32..20).map(|number| format!("f{number:02}")).collect();
		let project = Project::new(&[]);
		for (number, name) in name_list.iter().enumerate() {
			project.write(name, if bad_set.contains(&number) { "bad" } else { "GOOD" });
		}
		let step = ScriptedStep::new(|call| {
			if holds_bad(call) {
				exit(1, "refused")
			} else {
				rewritten(call, <[u8]>::to_ascii_uppercase)
			}
		});
		let path_list: Vec<&str> = name_list.iter().map(String::as_str).collect();

		let rewrite = FormatCase::copy(&["x"]).judge(&project, &step, &path_list);

		let failed: Vec<Subject> = rewrite
			.judgment
			.failed_list
			.iter()
			.map(|unit| unit.subject.clone())
			.collect();
		let expected: Vec<&str> = bad_set.iter().map(|number| path_list[*number]).collect();
		assert_eq!(failed, file_list(&expected));
		assert_eq!(rewrite.judgment.passed_list.len().saturating_add(bad_set.len()), 20);
	}
}
