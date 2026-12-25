use std::path::{Path, PathBuf};

use capture::{Captured, StepEnd};
use finding::{Finding, Parser};
use verdict::{Breakage, JudgeEnd, Judgment, Subject};

use crate::test_support::{Bench, FakeTool, ran, ran_with_error};

fn broken(judgment: &Judgment) -> &Breakage {
	assert_eq!(judgment.passed_list, []);
	assert_eq!(judgment.failed_list, []);
	let JudgeEnd::Broken(breakage) = &judgment.end else {
		panic!("{judgment:#?}");
	};
	breakage
}

fn project(end: &StepEnd) -> Judgment {
	project_bench().judge(&FakeTool::new(|_| end.clone()))
}

fn project_bench() -> Bench {
	let mut bench = Bench::new(&["tool"], vec![Subject::Project]);
	bench.command.finding_exit_list = vec![1_i32];
	bench
}

#[test]
fn pass_code_without_a_finding_passes() {
	let judgment = project(&ran(0, "all good"));
	assert!(judgment.passed());
	assert_eq!(judgment.passed_list, [Subject::Project]);
	assert_eq!(judgment.note, None);
	assert_eq!(judgment.text, "$ tool\nall good");
}

#[test]
fn pass_code_with_an_error_finding_fails() {
	let judgment = project(&ran(0, "a.sh:3: error: broken"));
	assert_eq!(judgment.passed_list, []);
	let unit = &judgment.failed_list[0];
	assert_eq!(unit.subject, Subject::Project);
	assert!(unit.is_proven);
	assert_eq!(
		unit.failure.finding_list,
		[Finding::error("broken").at("a.sh").line(3)]
	);
}

#[test]
fn warning_fails_only_when_the_command_says_so() {
	let end = ran(0, "a.sh:3: warning: odd");
	let judgment = project(&end);
	assert!(judgment.passed());
	assert!(judgment.text.contains("a.sh:3: warning: odd"));
	let mut bench = project_bench();
	bench.command.warning_fails = true;
	let refused = bench.judge(&FakeTool::new(|_| end.clone()));
	assert_eq!(refused.passed_list, []);
	assert!(refused.failed_list[0].is_proven);
}

#[test]
fn finding_code_without_a_finding_fails_unproven() {
	let judgment = project(&ran(1, ""));
	let unit = &judgment.failed_list[0];
	assert!(!unit.is_proven);
	assert_eq!(unit.failure.finding_list, [Finding::error("exit code 1")]);
	assert_eq!(judgment.text, "$ tool\nexit code 1");
}

#[test]
fn finding_code_with_text_only_shows_its_end() {
	let judgment = project(&ran(1, "one\ntwo\n\nthree\nfour\nfive\nsix\n  seven\n"));
	assert_eq!(
		judgment.failed_list[0].failure.finding_list,
		[Finding::error("seven").detailed("one\ntwo\nthree\nfour\nfive\nsix")]
	);
}

#[test]
fn error_line_of_the_tool_is_the_headline_of_a_failure_without_finding() {
	let help = "For more information, try '--help'.\n";
	let judgment = project(&ran(1, &format!("start\nerror: bad argument\n{help}")));
	assert_eq!(
		judgment.failed_list[0].failure.finding_list,
		[Finding::error("bad argument").detailed(format!("start\n{help}").trim_end())]
	);
	let ended = project(&ran_with_error(
		Some(78_i32),
		&format!("start\nerror: bad argument\n{help}"),
	));
	assert_eq!(
		broken(&ended).message,
		"tool ended with exit code 78: bad argument"
	);
}

#[test]
fn unlisted_exit_code_is_broken_even_with_a_finding() {
	let judgment = project(&ran_with_error(
		Some(78_i32),
		"\nbad key in typos.toml\na.sh:1: error: broken\n",
	));
	assert_eq!(
		broken(&judgment).message,
		"tool ended with exit code 78: bad key in typos.toml"
	);
}

#[test]
fn every_other_code_is_a_finding_code_without_a_list() {
	let mut bench = project_bench();
	bench.command.finding_exit_list = Vec::new();
	let judgment = bench.judge(&FakeTool::new(|_| ran(127, "")));
	assert_eq!(judgment.end, JudgeEnd::Judged);
	assert_eq!(judgment.failed_list.len(), 1);
}

#[test]
fn death_by_a_signal_is_broken() {
	let mut bench = project_bench();
	bench.command.finding_exit_list = Vec::new();
	let judgment = bench.judge(&FakeTool::new(|_| ran_with_error(None, "")));
	assert_eq!(broken(&judgment).message, "tool was killed by a signal");
	assert_eq!(judgment.text, "$ tool\nkilled by a signal");
}

#[test]
fn cut_report_is_broken_whatever_the_code() {
	let mut bench = project_bench();
	bench.command.parser = Parser::Shellcheck;
	for code in [0_i32, 1_i32] {
		let judgment = bench.judge(&FakeTool::new(|_| {
			ran(code, r#"{"comments":[{"file":"a.sh","line":1,"#)
		}));
		assert_eq!(
			broken(&judgment).message,
			"tool gave no verdict: its JSON report is not readable"
		);
	}
}

#[test]
fn output_that_is_not_utf_8_is_read() {
	let judgment = project(&StepEnd::Ran(Captured {
		code: Some(1_i32),
		stderr: b"\xff\xfe".to_vec(),
		stdout: b"a.sh:3: error: \xff broken\n".to_vec(),
	}));
	let finding = &judgment.failed_list[0].failure.finding_list[0];
	assert_eq!(finding.path.as_deref(), Some(Path::new("a.sh")));
	assert!(finding.message.ends_with("broken"));
}

#[test]
fn large_output_is_judged_like_a_small_one() {
	let noise = "nothing to see\n".repeat(10_000);
	assert!(project(&ran(0, &noise)).passed());
	let judgment = project(&ran(0, &format!("{noise}a.sh:3: error: broken\n")));
	assert_eq!(judgment.failed_list[0].failure.finding_list.len(), 1);
}

#[test]
fn program_that_does_not_start_is_missing() {
	let judgment = project(&StepEnd::NotStarted("no such file".to_owned()));
	let breakage = broken(&judgment);
	assert_eq!(breakage.message, "cannot start tool: no such file");
	assert_eq!(breakage.missing_program.as_deref(), Some("tool"));
	assert_eq!(judgment.text, "$ tool\ncannot start tool: no such file");
}

#[test]
fn folder_that_does_not_exist_is_no_missing_program() {
	let mut bench = project_bench();
	bench.subject_list = vec![Subject::Directory(PathBuf::from("gone"))];
	let judgment = bench.judge(&FakeTool::new(|_| StepEnd::NotStarted("x".to_owned())));
	let breakage = broken(&judgment);
	assert_eq!(
		breakage.message,
		"cannot start tool: the folder gone does not exist"
	);
	assert_eq!(breakage.missing_program, None);
}

#[test]
fn time_limit_keeps_the_text_and_gives_no_verdict() {
	let judgment = project(&StepEnd::TimedOut(Captured {
		code: Some(0_i32),
		stderr: Vec::new(),
		stdout: b"still at it".to_vec(),
	}));
	assert_eq!(judgment.end, JudgeEnd::TimedOut);
	assert_eq!(judgment.passed_list, []);
	assert_eq!(judgment.text, "$ tool\nstill at it\ntimed out");
}

#[test]
fn stop_gives_no_verdict() {
	let judgment = project(&StepEnd::Stopped);
	assert_eq!(judgment.end, JudgeEnd::Stopped);
	assert_eq!(judgment.passed_list, []);
	assert_eq!(judgment.text, "$ tool\nstopped");
}

#[test]
fn finding_outside_of_the_project_proves_nothing() {
	let judgment = project(&ran(
		1,
		"/etc/rc:1: error: broken\n../b.sh:1: error: broken\n",
	));
	assert_eq!(judgment.failed_list[0].failure.finding_list.len(), 2);
	assert!(!judgment.failed_list[0].is_proven);
}
