use capture::{Captured, StepEnd};
use tokio::sync::Semaphore;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::judge_command;
use crate::test_support::{Bench, FakeTool, file_list_of, ran};

fn bench(file_count: usize) -> Bench {
	let name_list: Vec<String> = (0..file_count)
		.map(|number| format!("{number:02}.sh"))
		.collect();
	let reference_list: Vec<&str> = name_list.iter().map(String::as_str).collect();
	let mut bench = Bench::of_file(&["tool"], &reference_list);
	bench.command.file_limit = Some(1);
	bench
}

fn is_file(judgment: &Judgment, name: &str) -> bool {
	judgment
		.passed_list
		.iter()
		.any(|subject| subject.path().is_some_and(|path| path.ends_with(name)))
}

#[test]
fn calls_share_the_permits() {
	let mut bench = bench(12);
	bench.permit_count = 3;
	let tool = FakeTool::new(|_| ran(0, ""));
	assert_eq!(bench.judge(&tool).passed_list.len(), 12);
	assert_eq!(tool.widest.get(), 3);
	let permit = Semaphore::new(2);
	let shared = FakeTool::new(|_| ran(0, ""));
	assert!(bench.run_with(&shared, &permit, judge_command).passed());
	assert_eq!(shared.widest.get(), 2);
	assert_eq!(permit.available_permits(), 2);
}

#[test]
fn nothing_starts_after_a_call_that_gave_no_verdict() {
	for end in [
		StepEnd::NotStarted("gone".to_owned()),
		StepEnd::Stopped,
		StepEnd::TimedOut(Captured::default()),
		StepEnd::Ran(Captured::default()),
	] {
		let mut bench = bench(12);
		bench.permit_count = 2;
		let tool = FakeTool::new(|call| {
			if file_list_of(call).contains(&"03.sh".to_owned()) {
				end.clone()
			} else {
				ran(0, "")
			}
		});
		let judgment = bench.judge(&tool);
		assert_ne!(judgment.end, JudgeEnd::Judged);
		assert!(!judgment.passed());
		assert!(tool.call_list.borrow().len() < 7);
		assert!(is_file(&judgment, "00.sh"));
		assert!(!is_file(&judgment, "03.sh"));
		assert_eq!(judgment.failed_list, []);
	}
}

#[test]
fn stop_in_the_first_variant_passes_nothing() {
	let mut bench = bench(3);
	bench.command.argv.push("{variant}".to_owned());
	bench.command.variant_list = vec![Vec::new(), vec!["--all".to_owned()]];
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"02.sh".to_owned()) {
			StepEnd::Stopped
		} else {
			ran(0, "")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(judgment.end, JudgeEnd::Stopped);
	assert_eq!(judgment.passed_list, []);
	assert_eq!(tool.argv_list().len(), 3);
}

#[test]
fn stop_wins_over_a_broken_call() {
	let mut bench = bench(2);
	bench.permit_count = 2;
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"00.sh".to_owned()) {
			StepEnd::Ran(Captured::default())
		} else {
			StepEnd::Stopped
		}
	});
	assert_eq!(bench.judge(&tool).end, JudgeEnd::Stopped);
}

#[test]
fn closed_permits_stop_the_check() {
	let permit = Semaphore::new(1);
	permit.close();
	let tool = FakeTool::new(|_| ran(0, ""));
	let judgment = bench(2).run_with(&tool, &permit, judge_command);
	assert_eq!(judgment.end, JudgeEnd::Stopped);
	assert_eq!(tool.argv_list().len(), 0);
}

#[test]
fn broken_call_does_not_wait_for_permits_held_by_others() {
	let mut bench = bench(3);
	bench.permit_count = 3;
	let permit = Semaphore::new(2);
	let held = permit.try_acquire().unwrap();
	let tool = FakeTool::new(|_| StepEnd::Ran(Captured::default()));
	let judgment = bench.run_with(&tool, &permit, judge_command);
	assert!(matches!(judgment.end, JudgeEnd::Broken(_)));
	assert_eq!(tool.argv_list().len(), 1);
	drop(held);
}

#[test]
fn project_takes_no_permit() {
	let mut bench = bench(0);
	bench.subject_list = vec![Subject::Project];
	let permit = Semaphore::new(1);
	let held = permit.try_acquire().unwrap();
	assert!(
		bench
			.run_with(&FakeTool::new(|_| ran(0, "")), &permit, judge_command)
			.passed()
	);
	drop(held);
}
