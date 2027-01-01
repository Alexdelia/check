use std::fs;

use crate::answer::{Answer, NameSource, Status};
use crate::runner::Ended;
use crate::test_support::{answered, plan};

fn ended(code: i32, output: &str) -> Ended {
	Ended {
		code: Some(code),
		output: output.as_bytes().to_vec(),
		..Ended::default()
	}
}

fn document(passed: bool, status: &str, more: &str) -> String {
	format!(
		"{{\"passed\":{passed},\"error\":null,\"check\":[{{\"name\":\"suite\",\"status\":\"{status}\",\"cached\":false,\"finding\":[],\"log\":null,\"message\":null,\"reason\":null,\"unit\":{{\"run\":1,\"total\":2}}{more}}}]}}"
	)
}

fn trouble(ended: &Ended) -> String {
	Answer::of(ended, &plan("cargo"))
		.trouble
		.expect("no trouble")
}

#[test]
fn a_document_that_cannot_be_trusted_is_a_trouble() {
	assert!(trouble(&ended(0, "")).starts_with("no readable document"));
	assert!(trouble(&ended(0, &document(true, "fine", ""))).contains("fine"));
	assert!(trouble(&ended(0, &document(false, "failed", ""))).contains("contradict"));
	assert!(trouble(&ended(1, &document(true, "passed", ""))).contains("contradict"));
	assert_eq!(trouble(&Ended::default()), "killed by a signal");
	let late = Ended {
		is_late: true,
		..ended(124, "")
	};
	assert_eq!(trouble(&late), "no answer in time");
	let refused = "{\"passed\":false,\"check\":[],\"error\":{\"message\":\"no check.toml\"}}";
	assert_eq!(trouble(&ended(78, refused)), "no check.toml");
}

#[test]
fn a_reason_beside_judged_checks_is_a_refusal_and_no_trouble() {
	let text = document(false, "passed", "").replace(
		"\"error\":null",
		"\"error\":{\"message\":\"compiled by nothing: src/idle.rs\"}",
	);
	let of_run = Answer::of(&ended(1, &text), &plan("cargo"));
	let of_commit = Answer::of_commit(&ended(1, ""), &ended(0, &text), &plan("cargo"));
	for answer in [of_run, of_commit] {
		assert_eq!(answer.trouble, None);
		assert_eq!(
			answer.refusal.as_deref(),
			Some("compiled by nothing: src/idle.rs")
		);
	}
	let fine = Answer::of(&ended(0, &document(true, "passed", "")), &plan("cargo"));
	assert_eq!(fine.refusal, None);
}

#[test]
fn failing_tests_are_read_from_the_log_a_document_names() {
	let folder = tempfile::tempdir().expect("no folder");
	let log = folder.path().join("suite.log");
	fs::write(
		&log,
		"test a::two ... FAILED\ntest result: FAILED. 4 passed; 1 failed;\n",
	)
	.expect("not written");
	let text = document(false, "failed", "").replace(
		"\"log\":null",
		&format!("\"log\":\"{log}\"", log = log.display()),
	);
	let answer = Answer::of(&ended(1, &text), &plan("cargo"));
	assert_eq!(answer.trouble, None);
	assert_eq!(answer.check[0].failed, ["a::two"]);
	assert_eq!(answer.check[0].test_run, Some(5));
}

#[test]
fn a_name_counts_only_as_a_whole_word() {
	let mut check = answered(Status::Failed, &["a::one"]);
	check.finding_text = "a::two failed\nsee b::a::six and a::seven_more".to_owned();
	for (test, count) in [
		("a::one", 1),
		("a::two", 1),
		("a::six", 0),
		("a::seven", 0),
		("", 0),
	] {
		assert_eq!(
			check.named_count(test, NameSource::FindingOrLog),
			count,
			"{test}"
		);
	}
}

#[test]
fn a_report_after_a_commit_that_cannot_be_trusted_is_a_trouble() {
	let commit = ended(0, "");
	let of = |report: &Ended| Answer::of_commit(&commit, report, &plan("cargo"));
	let fine = of(&ended(0, &document(true, "passed", "")));
	assert_eq!((fine.trouble, fine.check.len()), (None, 1));
	let refused = "{\"passed\":false,\"check\":[],\"error\":{\"message\":\"no such run\"}}";
	for (report, wanted) in [
		(ended(101, ""), "`check report`, exit 101"),
		(ended(0, "{broken"), "no readable document"),
		(Ended::default(), "killed by a signal"),
		(ended(64, refused), "exit 64: no such run"),
		(ended(0, refused), "no such run"),
		(ended(1, &document(true, "passed", "")), "exit 1"),
	] {
		let answer = of(&report);
		let trouble = answer.trouble.expect("no trouble");
		assert!(trouble.contains(wanted), "{wanted}: {trouble}");
		assert!(answer.passed);
	}
}
