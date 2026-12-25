use std::path::{Path, PathBuf};

use finding::{Finding, Parser, Severity};
use setting::FileArgument;
use verdict::{JudgeEnd, JudgeProgress, Judgment, Subject};

use crate::test_support::{Bench, FakeTool, file_list_of, ran};

const FOUR: [&str; 4] = ["a.sh", "b.sh", "c.sh", "d.sh"];

fn failed_name_list(judgment: &Judgment) -> Vec<String> {
	judgment
		.failed_list
		.iter()
		.map(|unit| name(&unit.subject))
		.collect()
}

fn name(subject: &Subject) -> String {
	subject
		.path()
		.unwrap_or_else(|| Path::new("project"))
		.to_string_lossy()
		.into_owned()
}

fn passed_name_list(judgment: &Judgment) -> Vec<String> {
	judgment.passed_list.iter().map(name).collect()
}

#[test]
fn files_beside_a_failed_one_pass_only_from_a_run_of_their_own() {
	let bench = Bench::of_file(&["tool"], &FOUR);
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"b.sh".to_owned()) {
			ran(1, "b.sh:1: error: broken\nb.sh:2: warning: odd\n")
		} else {
			ran(0, "")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(
		tool.argv_list(),
		["tool a.sh b.sh c.sh d.sh", "tool a.sh c.sh d.sh"]
	);
	assert_eq!(*tool.label_list.borrow(), ["tool", "tool.2"]);
	assert_eq!(failed_name_list(&judgment), ["b.sh"]);
	assert_eq!(passed_name_list(&judgment), ["a.sh", "c.sh", "d.sh"]);
	let unit = &judgment.failed_list[0];
	assert!(unit.is_proven);
	assert_eq!(
		unit.failure.finding_list,
		[
			Finding::error("broken").at("b.sh").line(1),
			Finding::warning("odd").at("b.sh").line(2),
		]
	);
	assert_eq!(
		judgment.text,
		"$ tool a.sh b.sh c.sh d.sh\nb.sh:1: error: broken\nb.sh:2: warning: odd\nexit code 1\n$ tool a.sh c.sh d.sh"
	);
	assert_eq!(
		*bench.progress_list.borrow(),
		[
			JudgeProgress {
				done: 1,
				failed: 1,
				total: 4
			},
			JudgeProgress {
				done: 4,
				failed: 1,
				total: 4
			},
		]
	);
}

#[test]
fn rest_that_still_fails_does_not_pass() {
	let bench = Bench::of_file(&["tool"], &["a.sh", "b.sh"]);
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"b.sh".to_owned()) {
			ran(1, "b.sh:1: error: broken\n")
		} else {
			ran(1, "")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(judgment.passed_list, []);
	assert_eq!(failed_name_list(&judgment), ["a.sh", "b.sh"]);
	assert_eq!(
		judgment.failed_list[0].failure.finding_list,
		[Finding::error("exit code 1").at("a.sh")]
	);
	assert!(!judgment.failed_list[0].is_proven);
}

#[test]
fn pass_code_fails_the_named_file_only() {
	let bench = Bench::of_file(&["tool"], &FOUR);
	let tool = FakeTool::new(|_| ran(0, "c.sh:1: error: broken\n"));
	let judgment = bench.judge(&tool);
	assert_eq!(tool.argv_list().len(), 1);
	assert_eq!(failed_name_list(&judgment), ["c.sh"]);
	assert_eq!(passed_name_list(&judgment), ["a.sh", "b.sh", "d.sh"]);
}

#[test]
fn finding_about_another_file_is_traced_to_the_file_that_causes_it() {
	let bench = Bench::of_file(&["tool"], &FOUR);
	for code in [0_i32, 1_i32] {
		let tool = FakeTool::new(|call| {
			if file_list_of(call).contains(&"c.sh".to_owned()) {
				ran(code, "lib/shared.sh:9: error: broken\n")
			} else {
				ran(0, "")
			}
		});
		let judgment = bench.judge(&tool);
		assert_eq!(failed_name_list(&judgment), ["c.sh"]);
		assert_eq!(passed_name_list(&judgment), ["a.sh", "b.sh", "d.sh"]);
		assert_eq!(
			judgment.failed_list[0].failure.finding_list,
			[Finding::error("broken").at("lib/shared.sh").line(9)]
		);
	}
}

#[test]
fn every_way_to_write_a_path_names_the_file() {
	let bench = Bench::of_file(&["tool"], &["a.sh", "part/b.sh"]).directory("part");
	let absolute = bench.root().join("part/b.sh").display().to_string();
	for path in ["b.sh", "./b.sh", "../part/b.sh", &absolute] {
		let judgment = bench.judge(&FakeTool::new(|call| {
			if file_list_of(call).contains(&"b.sh".to_owned()) {
				ran(1, &format!("{path}:1: error: broken\n"))
			} else {
				ran(0, "")
			}
		}));
		assert_eq!(failed_name_list(&judgment), ["part/b.sh"], "{path}");
		assert_eq!(passed_name_list(&judgment), ["a.sh"], "{path}");
		assert!(judgment.failed_list[0].is_proven, "{path}");
	}
}

#[test]
fn finding_without_a_path_is_never_given_the_path_of_the_file() {
	let mut bench = Bench::of_file(&["tool"], &["a.sh"]);
	bench.command.parser = Parser::Statix;
	let judgment = bench.judge(&FakeTool::new(|_| ran(0, "cannot read statix.toml")));
	let unit = &judgment.failed_list[0];
	assert_eq!(unit.failure.finding_list[0].path, None);
	assert!(!unit.is_proven);
}

#[test]
fn files_with_a_word_are_tried_apart_from_the_silent_ones() {
	let bench = Bench::of_file(&["tool"], &FOUR);
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"d.sh".to_owned()) {
			ran(1, "d.sh:1: note: odd [N1]\n")
		} else {
			ran(0, "")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(
		tool.argv_list(),
		[
			"tool a.sh b.sh c.sh d.sh",
			"tool a.sh b.sh c.sh",
			"tool d.sh"
		]
	);
	assert_eq!(failed_name_list(&judgment), ["d.sh"]);
	let unit = &judgment.failed_list[0];
	assert_eq!(unit.failure.finding_list[0].severity, Severity::Error);
	assert!(unit.is_proven);
}

#[test]
fn finding_that_did_not_fail_the_check_keeps_its_severity() {
	let bench = Bench::of_file(&["tool"], &["a.sh"]);
	let judgment = bench.judge(&FakeTool::new(|_| {
		ran(1, "a.sh:1: error: bad\na.sh:2: warning: odd\n")
	}));
	let severity_list: Vec<Severity> = judgment.failed_list[0]
		.failure
		.finding_list
		.iter()
		.map(|finding| finding.severity)
		.collect();
	assert_eq!(severity_list, [Severity::Error, Severity::Warning]);
}

#[test]
fn too_many_unexplained_failures_end_the_search() {
	let name_list: Vec<String> = (0_i32..200_i32)
		.map(|number| format!("{number}.sh"))
		.collect();
	let reference_list: Vec<&str> = name_list.iter().map(String::as_str).collect();
	let bench = Bench::of_file(&["tool"], &reference_list);
	let tool = FakeTool::new(|_| ran(1, ""));
	let judgment = bench.judge(&tool);
	let JudgeEnd::Broken(breakage) = &judgment.end else {
		panic!("{judgment:#?}");
	};
	assert_eq!(
		breakage.message,
		"32 runs were not enough to tell which files fail"
	);
	assert_eq!(tool.argv_list().len(), 33);
	assert_eq!(judgment.passed_list, []);
}

#[test]
fn file_failed_by_one_variant_fails() {
	let mut bench = Bench::of_file(&["tool", "{variant}"], &["a.sh", "b.sh"]);
	bench.command.variant_list = vec![Vec::new(), vec!["--all".to_owned(), "x".to_owned()]];
	let tool = FakeTool::new(|call| {
		let word_list = file_list_of(call);
		if word_list.contains(&"--all".to_owned()) {
			ran(0, "a.sh:1: error: broken\n")
		} else {
			ran(0, "a.sh:1: error: broken\nb.sh:1: error: broken\n")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(
		tool.argv_list(),
		["tool a.sh b.sh", "tool --all x a.sh b.sh"]
	);
	assert_eq!(failed_name_list(&judgment), ["a.sh", "b.sh"]);
	assert_eq!(judgment.failed_list[0].failure.finding_list.len(), 1);
	assert_eq!(judgment.passed_list, []);
}

#[test]
fn subject_given_twice_is_judged_once() {
	let bench = Bench::of_file(&["tool"], &["a.sh", "a.sh"]);
	let tool = FakeTool::new(|_| ran(0, ""));
	assert_eq!(passed_name_list(&bench.judge(&tool)), ["a.sh"]);
	assert_eq!(tool.argv_list(), ["tool a.sh"]);
}

#[test]
fn command_without_a_file_argument_judges_all_files_at_once() {
	let mut bench = Bench::of_file(&["tool"], &FOUR);
	bench.command.file_argument = FileArgument::Unused;
	let tool = FakeTool::new(|_| ran(1, ""));
	let judgment = bench.judge(&tool);
	assert_eq!(tool.argv_list(), ["tool"]);
	assert_eq!(judgment.failed_list.len(), 4);
	assert_eq!(judgment.passed_list, []);
}

#[test]
fn directories_run_in_their_folder() {
	let subject_list = ["one", "two"]
		.map(|name| Subject::Directory(PathBuf::from(name)))
		.to_vec();
	let mut bench = Bench::new(&["tool"], subject_list);
	bench.command.file_argument = FileArgument::Unused;
	let tool = FakeTool::new(|call| {
		if call.directory().ends_with("two") {
			ran(1, "main.tf:1: error: broken\n")
		} else {
			ran(0, "")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(passed_name_list(&judgment), ["one"]);
	assert_eq!(failed_name_list(&judgment), ["two"]);
	assert_eq!(
		judgment.failed_list[0].failure.finding_list,
		[Finding::error("broken").at("two/main.tf").line(1)]
	);
	assert!(
		judgment
			.text
			.starts_with("$ tool\nin one\n$ tool\nin two\n")
	);
}
