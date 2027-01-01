use std::collections::BTreeSet;

use finding::Severity;
use verdict::Subject;

use crate::test_support::{Bench, FakeTool, failed_name_list, file_list_of, passed_name_list, ran};

const FOUR: [&str; 4] = ["a.sh", "b.sh", "c.sh", "d.sh"];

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
fn strongest_findings_explain_a_bad_exit_without_an_error() {
	let mut bench = Bench::of_file(&["tool"], &FOUR);
	bench.command.warning_fails = false;
	let tool = FakeTool::new(|call| {
		let file_list = file_list_of(call);
		let is_bad = file_list.contains(&"b.sh".to_owned());
		let text: String = file_list
			.iter()
			.map(|name| match name.as_str() {
				"b.sh" => "b.sh:1: warning: odd\n".to_owned(),
				_ => format!("{name}:1: note: a word\n"),
			})
			.collect();
		ran(i32::from(is_bad), &text)
	});
	let judgment = bench.judge(&tool);

	assert_eq!(failed_name_list(&judgment), ["b.sh"]);
	assert_eq!(passed_name_list(&judgment), ["a.sh", "c.sh", "d.sh"]);
	assert_eq!(
		tool.argv_list(),
		[
			"tool a.sh b.sh c.sh d.sh",
			"tool a.sh c.sh d.sh",
			"tool b.sh"
		]
	);
}

#[test]
fn failed_file_knows_the_files_that_failed_with_it() {
	let bench = Bench::of_file(&["tool"], &FOUR);
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"a.sh".to_owned()) {
			ran(1, "a.sh:1: error: bad\nb.sh:1: error: read by a.sh\n")
		} else {
			ran(0, "")
		}
	});
	let judgment = bench.judge(&tool);
	let group = BTreeSet::from(["a.sh", "b.sh"].map(|file| Subject::File(file.into())));

	assert!(judgment.failed_list.iter().all(|unit| *unit.group == group));
	assert_eq!(judgment.failed_list.len(), 2);
}

#[test]
fn files_that_all_have_a_word_fail_together() {
	let bench = Bench::of_file(&["tool"], &FOUR);
	let tool = FakeTool::new(|call| {
		let name_list = file_list_of(call);
		ran(
			1,
			&format!(
				"{lines}:1: note: odd [N1]\n",
				lines = name_list.join(":1: note: odd [N1]\n")
			),
		)
	});
	let judgment = bench.judge(&tool);

	assert_eq!(failed_name_list(&judgment), FOUR);
	assert_eq!(tool.argv_list().len(), 1);
}
