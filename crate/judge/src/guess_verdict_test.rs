use std::path::PathBuf;

use finding::{Finding, Parser, Severity};
use setting::FileArgument;
use verdict::{JudgeEnd, Remark, Subject};

use crate::test_support::{Bench, FakeTool, failed_name_list, file_list_of, ran};

const SARIF: &str = concat!(
	r#"{"runs":[{"tool":{"driver":{"name":"x"}},"results":["#,
	r#"{"level":"error","message":{"text":"bad"},"locations":[{"physicalLocation":"#,
	r#"{"artifactLocation":{"uri":"a.sh"},"region":{"startLine":3}}}]},"#,
	r#"{"level":"warning","message":{"text":"odd"}}]}]}"#,
);

fn guessing(mut bench: Bench) -> Bench {
	bench.command.parser = Parser::Guess;
	bench.project_list = ["a.sh", "b.sh", "c.sh", "d.sh"].map(PathBuf::from).to_vec();
	bench
}

fn project_bench() -> Bench {
	guessing(Bench::new(&["tool"], vec![Subject::Project]))
}

fn guessed(message: &str, path: &str, line: u32) -> Finding {
	Finding {
		is_guess: true,
		..Finding::error(message).at(path).line(line)
	}
}

#[test]
fn guess_tells_where_a_failure_is_and_proves_nothing() {
	let output = "a.sh:3: error: bad\nb.sh:4: warning: odd\n";
	let judgment = project_bench().judge(&FakeTool::new(|_| ran(1, output)));
	let unit = &judgment.failed_list[0];
	assert_eq!(
		unit.failure.finding_list,
		[
			guessed("bad", "a.sh", 3),
			Finding {
				severity: Severity::Warning,
				..guessed("odd", "b.sh", 4)
			}
		]
	);
	assert_eq!(unit.failure.text, output.trim_end());
	assert!(!unit.is_proven);
}

#[test]
fn guess_never_turns_a_pass_into_a_failure() {
	for output in [
		"a.sh:3: error: bad\n",
		"::error file=a.sh,line=3::bad\n",
		SARIF,
	] {
		let judgment = project_bench().judge(&FakeTool::new(|_| ran(0, output)));
		assert!(judgment.passed(), "{output}");
		assert_eq!(judgment.failed_list, []);
	}
}

#[test]
fn guess_leaves_an_unexpected_exit_broken() {
	let mut bench = project_bench();
	bench.command.finding_exit_list = vec![1_i32];
	let judgment = bench.judge(&FakeTool::new(|_| ran(2, "a.sh:3: error: bad\n")));
	assert!(matches!(judgment.end, JudgeEnd::Broken(_)), "{judgment:#?}");
	assert_eq!(judgment.failed_list, []);
}

#[test]
fn named_raw_parser_guesses_nothing() {
	let mut bench = project_bench();
	bench.command.parser = Parser::Raw;
	let judgment = bench.judge(&FakeTool::new(|_| ran(1, "a.sh:3: error: bad\n")));
	let finding = &judgment.failed_list[0].failure.finding_list[0];
	assert_eq!((finding.is_guess, &finding.path), (false, &None));
}

#[test]
fn output_without_a_place_is_told_as_before() {
	let judgment = project_bench().judge(&FakeTool::new(|_| ran(1, "one\nerror: two\n")));
	assert_eq!(
		judgment.failed_list[0].failure.finding_list,
		[Finding::error("two").detailed("one")]
	);
}

#[test]
fn files_are_tried_apart_whatever_the_guess_says() {
	let bench = guessing(Bench::of_file(&["tool"], &["a.sh", "b.sh", "c.sh", "d.sh"]));
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"d.sh".to_owned()) {
			ran(1, "a.sh:3: error: bad\n")
		} else {
			ran(0, "")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(failed_name_list(&judgment), ["d.sh"]);
	assert!(!judgment.failed_list[0].is_proven);
}

#[test]
fn passed_check_tells_of_the_document_nobody_reads() {
	let remark = |output: &str| {
		let judgment = project_bench().judge(&FakeTool::new(|_| ran(0, output)));
		judgment.remark_list
	};
	assert_eq!(
		remark(SARIF),
		[Remark {
			help: Some("[check.tool] parser = \"sarif\" makes them count".to_owned()),
			message: "tool passed, but its output holds 2 findings".to_owned(),
		}]
	);
	assert_eq!(
		remark("::warning file=a.sh,line=3::odd\n"),
		[Remark {
			help: Some(
				"[check.tool] parser = \"github\", warning_fails = true makes them count"
					.to_owned()
			),
			message: "tool passed, but its output holds 1 finding".to_owned(),
		}]
	);
	assert_eq!(remark("a.sh:3: error: bad\n"), []);
}

#[test]
fn failed_check_and_declared_parser_tell_no_unread_document() {
	let failed = project_bench().judge(&FakeTool::new(|_| ran(1, SARIF)));
	assert_eq!(failed.remark_list, []);
	assert_eq!(
		failed.failed_list[0].failure.finding_list[0],
		guessed("bad", "a.sh", 3)
	);
	let mut bench = project_bench();
	bench.command.parser = Parser::Raw;
	let passed = bench.judge(&FakeTool::new(|_| ran(0, SARIF)));
	assert_eq!(passed.remark_list, []);
}

#[test]
fn whole_batch_failure_shares_the_guess_between_its_files() {
	let mut bench = guessing(Bench::of_file(&["tool"], &["a.sh", "b.sh", "c.sh"]));
	bench.command.file_limit = Some(1);
	let judgment = bench.judge(&FakeTool::new(|call| {
		let name = file_list_of(call).remove(0);
		ran(1, &format!("{name}:3: error: bad\n"))
	}));
	for unit in &judgment.failed_list {
		let path = unit.subject.path().unwrap().to_string_lossy().into_owned();
		assert_eq!(unit.failure.finding_list, [guessed("bad", &path, 3)]);
	}
	assert_eq!(judgment.failed_list.len(), 3);
}

#[test]
fn files_judged_only_together_share_the_guess() {
	let mut bench = guessing(Bench::of_file(&["tool"], &["a.sh", "b.sh", "c.sh"]));
	bench.command.file_argument = FileArgument::Unused;
	let output = "a.sh:3: error: bad\nd.sh:4: error: odd\n";
	let judgment = bench.judge(&FakeTool::new(|_| ran(1, output)));
	let told_list: Vec<Vec<Finding>> = judgment
		.failed_list
		.iter()
		.map(|unit| unit.failure.finding_list.clone())
		.collect();
	assert_eq!(
		told_list,
		[
			vec![guessed("bad", "a.sh", 3), guessed("odd", "d.sh", 4)],
			Vec::new(),
			Vec::new(),
		]
	);
}

#[test]
fn check_that_failed_elsewhere_never_says_it_passed() {
	let mut bench = guessing(Bench::of_file(&["tool"], &["a.sh", "b.sh"]));
	bench.command.file_limit = Some(1);
	let judgment = bench.judge(&FakeTool::new(|call| {
		if file_list_of(call) == ["a.sh"] {
			ran(0, SARIF)
		} else {
			ran(1, "")
		}
	}));
	assert_eq!(judgment.failed_list.len(), 1);
	assert_eq!(judgment.remark_list, []);
}

fn failed_list(output: &str) -> Vec<Finding> {
	let judgment = project_bench().judge(&FakeTool::new(|_| ran(1, output)));
	judgment.failed_list[0].failure.finding_list.clone()
}

#[test]
fn error_line_no_guess_holds_is_told_after_the_guess() {
	let finding_list = failed_list("a.sh:3: error: bad thing\nerror: cannot reach the database\n");
	assert_eq!(finding_list[0], guessed("bad thing", "a.sh", 3));
	assert_eq!(finding_list[1].message, "cannot reach the database");
	assert_eq!((finding_list.len(), finding_list[1].is_guess), (2, false));
}

#[test]
fn guess_that_only_informs_is_no_error() {
	let output = "::notice file=a.sh,line=3::slow import\nerror: linker not found\n";
	let finding_list = failed_list(output);
	assert_eq!(finding_list[0].severity, Severity::Info);
	assert_eq!(finding_list[1].message, "linker not found");
}

#[test]
fn what_the_guess_left_out_is_counted_apart() {
	let output = "a.sh:3: error: bad thing\ngone.sh:4: error: odd thing\n";
	let judgment = project_bench().judge(&FakeTool::new(|_| ran(1, output)));
	let failure = &judgment.failed_list[0].failure;
	assert_eq!(failure.finding_list, [guessed("bad thing", "a.sh", 3)]);
	assert_eq!(failure.left_out.count, 1);
}

#[test]
fn run_without_a_place_is_told_beside_the_places_of_another() {
	let output_of = |name: &str| match name {
		"one" => "error: cannot link the program\n",
		"two" => "a.sh:3:1: warning: odd thing here\ngone.sh:4: error: gone\n",
		_ => "b.sh:4: error: bad thing here\n",
	};
	for order in [
		["one", "two", "three"],
		["two", "one", "three"],
		["three", "two", "one"],
	] {
		let mut bench = guessing(Bench::new(&["tool", "{variant}"], vec![Subject::Project]));
		bench.command.variant_list = order.map(|name| vec![name.to_owned()]).to_vec();
		let judgment = bench.judge(&FakeTool::new(|call| {
			let word = call.argv().last().unwrap().to_string_lossy().into_owned();
			ran(1, output_of(&word))
		}));
		let failure = &judgment.failed_list[0].failure;
		let message_list: Vec<&str> = failure
			.finding_list
			.iter()
			.map(|finding| finding.message.as_str())
			.collect();
		assert_eq!(message_list.len(), 3, "{order:?} {message_list:?}");
		assert_eq!(message_list[2], "cannot link the program", "{order:?}");
		assert_eq!(failure.left_out.count, 1, "{order:?}");
	}
}
