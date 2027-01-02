use capture::StepEnd;
use finding::Parser;
use setting::FileArgument;
use verdict::{JudgeEnd, JudgeProgress, Judgment, Subject};

use crate::test_support::{Bench, FakeTool, ran, ran_with_error};

fn bench(fix: &[&str], name_list: &[&str]) -> Bench {
	let mut bench = Bench::of_file(&["tool", "--check"], name_list);
	bench.command.finding_exit_list = vec![1_i32];
	bench.command.fix = Some(fix.iter().map(|&word| word.to_owned()).collect());
	bench
}

fn has_no_verdict(judgment: &Judgment) -> bool {
	judgment.failed_list.is_empty() && judgment.passed_list.is_empty()
}

#[test]
fn nothing_runs_without_a_fix() {
	let mut bench = bench(&[], &["a"]);
	bench.command.fix = None;
	let tool = FakeTool::new(|_| ran(0, ""));
	let judgment = bench.repair(&tool);
	assert_eq!(judgment.end, JudgeEnd::Judged);
	assert_eq!(judgment.text, "");
	assert_eq!(tool.argv_list().len(), 0);
}

#[test]
fn fix_runs_on_the_files_one_call_after_the_other() {
	let mut bench = bench(&["tool", "--fix"], &["a", "b", "c", "d", "e"]);
	bench.permit_count = 4;
	let tool = FakeTool::new(|_| ran(1, "b:1: error: cannot be repaired"));
	let judgment = bench.repair(&tool);
	assert_eq!(judgment.end, JudgeEnd::Judged);
	assert!(has_no_verdict(&judgment));
	assert_eq!(tool.argv_list(), ["tool --fix a b c d", "tool --fix e"]);
	assert_eq!(tool.widest.get(), 1);
	assert_eq!(
		bench.progress_list.borrow().last(),
		Some(&JudgeProgress {
			done: 5,
			failed: 0,
			kept: 5,
			total: 5
		})
	);
}

#[test]
fn words_of_a_fix_are_not_read_as_the_report_of_the_check() {
	let mut bench = bench(&["tool", "--fix"], &["a"]);
	bench.command.parser = Parser::Ruff;
	let judgment = bench.repair(&FakeTool::new(|_| ran(0, "{ 1 fixed")));
	assert_eq!(judgment.end, JudgeEnd::Judged);
	assert_eq!(judgment.text, "$ tool --fix a\n{ 1 fixed");
}

#[test]
fn unknown_code_ends_the_repair() {
	let mut bench = bench(&["tool", "{file}", "--fix"], &["a", "b"]);
	bench.command.file_limit = Some(1);
	let tool = FakeTool::new(|_| ran_with_error(Some(2_i32), "no such option"));
	let judgment = bench.repair(&tool);
	assert!(matches!(judgment.end, JudgeEnd::Broken(_)));
	assert_eq!(tool.argv_list(), ["tool a --fix"]);
	assert_eq!(
		bench.repair(&FakeTool::new(|_| StepEnd::Stopped)).end,
		JudgeEnd::Stopped
	);
}

#[test]
fn fix_works_in_the_project_even_when_the_check_works_on_a_copy() {
	let mut bench = bench(&["tool", "--fix"], &["a"]);
	bench.command.file_argument = FileArgument::Folder;
	let tool = FakeTool::new(|_| ran(0, ""));
	assert_eq!(bench.repair(&tool).end, JudgeEnd::Judged);
	assert_eq!(tool.argv_list(), ["tool --fix a"]);
	assert_eq!(tool.call_list.borrow()[0].directory(), bench.root());
}

#[test]
fn project_fix_takes_every_variant() {
	let mut bench = bench(&["tool", "--fix", "{variant}"], &[]);
	bench.subject_list = vec![Subject::Project];
	bench.command.file_argument = FileArgument::Unused;
	bench.command.variant_list = vec![Vec::new(), vec!["--all".to_owned()]];
	let tool = FakeTool::new(|_| ran(0, ""));
	assert_eq!(bench.repair(&tool).end, JudgeEnd::Judged);
	assert_eq!(tool.argv_list(), ["tool --fix", "tool --fix --all"]);
}
