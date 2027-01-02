use std::cell::Cell;
use std::path::{Path, PathBuf};

use capture::{Captured, StepEnd};
use finding::{Finding, Parser};
use verdict::{JudgeEnd, Subject};

use crate::test_support::{Bench, FakeTool, failed_name_list, file_list_of, passed_name_list, ran};

fn tap(mut bench: Bench) -> Bench {
	bench.command.parser = Parser::Tap;
	bench.write("test/a.bats", "");
	bench
}

fn told(bench: &Bench, code: i32, output: &str) -> Vec<Finding> {
	let judgment = bench.judge(&FakeTool::new(|_| ran(code, output)));
	judgment
		.failed_list
		.into_iter()
		.flat_map(|unit| unit.failure.finding_list)
		.collect()
}

#[test]
fn failed_line_or_short_run_with_exit_0_fails() {
	let bench = tap(Bench::new(&["tool"], vec![Subject::Project]));
	for (output, message) in [
		("1..1\nnot ok 1 a\n", "a"),
		("1..5\nok 1 a\n", "told 1 of 5 tests"),
		("1..0\n", "no test"),
		("hello\n", "no test"),
		("", "no test"),
	] {
		assert_eq!(told(&bench, 0, output)[0].message, message, "{output}");
	}
	assert_eq!(told(&bench, 0, "1..1\nok 1 a\n"), []);
}

#[test]
fn good_report_with_a_bad_exit_fails_with_its_text() {
	let bench = tap(Bench::new(&["tool"], vec![Subject::Project]));

	for (output, detail) in [
		("1..1\nok 1\n", None),
		("TAP version 14\n1..1\nnot ok 1 a # TODO b\n", None),
		(
			"1..1\nok 1 a\nteardown_suite broke\n",
			Some("teardown_suite broke"),
		),
		(
			"1..0 # skip no docker\nerror: disk full\n",
			Some("error: disk full"),
		),
		(
			"1..1\nnot ok 1 a2 # TODO x\n# (in test file a.bats, line 2)\n",
			Some("# (in test file a.bats, line 2)"),
		),
	] {
		let finding_list = told(&bench, 1, output);
		assert_eq!(finding_list.len(), 1, "{output}");
		assert_eq!(
			finding_list[0].message, "exit code 1, but no test failed",
			"{output}"
		);
		assert_eq!(finding_list[0].detail.as_deref(), detail, "{output}");
	}
}

#[test]
fn place_that_is_not_there_is_not_told() {
	let bench = tap(Bench::new(&["tool"], vec![Subject::Project]));
	let output = concat!(
		"1..2\n",
		"not ok 1 a\n# (in test file test/a.bats, line 3)\n",
		"not ok 2 b\n# see example.com/b:80\n",
	);

	let finding_list = told(&bench, 1, output);

	assert_eq!(
		finding_list[0].path.as_deref(),
		Some(Path::new("test/a.bats"))
	);
	assert_eq!(finding_list[0].line, Some(3));
	assert_eq!((&finding_list[1].path, finding_list[1].line), (&None, None));
}

#[test]
fn file_without_a_test_is_named() {
	let bench = tap(Bench::of_file(&["tool", "{file}"], &["test/a.bats"]));

	let finding_list = told(&bench, 1, "1..0\n");

	assert_eq!(finding_list[0].place(), "test/a.bats");
	assert_eq!(finding_list[0].message, "no test");
}

#[test]
fn run_that_skipped_all_passes_with_a_warning() {
	let bench = tap(Bench::new(
		&["tool"],
		vec![
			Subject::Directory(PathBuf::from("a")),
			Subject::Directory(PathBuf::from("b")),
		],
	));
	bench.write("a/x", "");
	bench.write("b/x", "");

	let judgment = bench.judge(&FakeTool::new(|_| ran(0, "1..0 # skip no docker\n")));

	assert!(judgment.passed());
	assert_eq!(judgment.note, None);
	assert_eq!(judgment.remark_list.len(), 1);
	assert_eq!(
		judgment.remark_list[0].message,
		"tool ran no test: all skipped, no docker +1"
	);
}

#[test]
fn batch_blames_the_test_file_that_failed() {
	let mut bench = tap(Bench::of_file(
		&["tool", "{file}"],
		&["test/a.bats", "test/b.bats"],
	));
	bench.write("test/b.bats", "");
	bench.command.parser = Parser::Tap;
	let tool = FakeTool::new(|call| {
		if file_list_of(call).iter().any(|file| file == "test/a.bats") {
			ran(
				1,
				"1..1\nnot ok 1 a\n# (in test file test/a.bats, line 3)\n",
			)
		} else {
			ran(0, "1..1\nok 1 b\n")
		}
	});

	let judgment = bench.judge(&tool);

	assert_eq!(failed_name_list(&judgment), ["test/a.bats"]);
	assert_eq!(passed_name_list(&judgment), ["test/b.bats"]);
}

#[test]
fn run_that_skipped_only_some_keeps_the_reason_as_a_note() {
	let bench = tap(Bench::new(
		&["tool"],
		vec![
			Subject::Directory(PathBuf::from("a")),
			Subject::Directory(PathBuf::from("b")),
		],
	));
	bench.write("a/x", "");
	bench.write("b/x", "");
	let call_count = Cell::new(0_u8);

	let judgment = bench.judge(&FakeTool::new(|_| {
		call_count.set(call_count.get() + 1);
		ran(
			0,
			if call_count.get() == 1 {
				"1..0 # skip\n"
			} else {
				"1..1\nok 1\n"
			},
		)
	}));

	assert!(judgment.passed());
	assert_eq!(judgment.note.as_deref(), Some("all skipped"));
	assert_eq!(judgment.remark_list, []);
}

#[test]
fn program_that_fails_alike_for_each_file_is_told_by_its_finding() {
	let name_list: Vec<String> = (0_u8..9).map(|number| format!("t{number}.bats")).collect();
	let bench = tap(Bench::of_file(
		&["tool", "{file}"],
		&name_list.iter().map(String::as_str).collect::<Vec<_>>(),
	));
	for name in &name_list {
		bench.write(name, "");
	}

	let judgment = bench.judge(&FakeTool::new(|_| ran(1, "TAP version 14\n1..0\n")));

	let JudgeEnd::Broken(breakage) = judgment.end else {
		panic!("{judgment:?}")
	};
	assert!(breakage.message.ends_with(": no test"), "{breakage:?}");
}

#[test]
fn run_that_broke_off_names_no_good_line_as_its_cause() {
	let mut bench = tap(Bench::new(&["tool"], vec![Subject::Project]));
	bench.command.finding_exit_list = vec![1_i32];
	for (output, cause) in [
		("1..3\nok 1 a\n", ""),
		("TAP version 14\n1..3\nok 1 a\n", ""),
		("1..1\nnot ok 1 a # TODO b\n", ""),
		("1..3\nok 1 a\nnot ok 2 b\n", ": not ok 2 b"),
		("1..3\nok 1 a\nno space left\n", ": no space left"),
		("1..3\nBail out! no database\n", ": Bail out! no database"),
	] {
		for (code, end) in [
			(None, "was killed by a signal"),
			(Some(3_i32), "ended with exit code 3"),
		] {
			let judgment = bench.judge(&FakeTool::new(|_| {
				StepEnd::Ran(Captured {
					code,
					stderr: Vec::new(),
					stdout: output.as_bytes().to_vec(),
				})
			}));

			let JudgeEnd::Broken(breakage) = judgment.end else {
				panic!("{judgment:?}")
			};
			assert_eq!(breakage.message, format!("tool {end}{cause}"), "{output}");
		}
	}
}

#[test]
fn first_line_of_a_tool_that_tells_no_tap_stays_its_cause() {
	let mut bench = Bench::new(&["tool"], vec![Subject::Project]);
	bench.command.finding_exit_list = vec![1_i32];

	let judgment = bench.judge(&FakeTool::new(|_| ran(3, "ok is no key of a.toml\n")));

	let JudgeEnd::Broken(breakage) = judgment.end else {
		panic!("{judgment:?}")
	};
	assert_eq!(
		breakage.message,
		"tool ended with exit code 3: ok is no key of a.toml"
	);
}
