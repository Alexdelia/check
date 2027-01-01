use std::path::PathBuf;

use finding::Finding;
use rust::{CoverageCount, CoverageFloor, CoverageReport, TestEnd, TestReport, UnfinishedTest};
use verdict::{JudgeEnd, Subject};

use crate::TestJudgment;

const COMPLETE: CoverageCount = CoverageCount {
	covered: 4,
	total: 4,
};
const FULL: CoverageFloor = CoverageFloor {
	function: 100.0,
	line: 100.0,
	region: 100.0,
};

const fn coverage(line: CoverageCount) -> CoverageReport {
	CoverageReport {
		floor: FULL,
		function: COMPLETE,
		line,
		region: COMPLETE,
	}
}

fn judged(report: TestReport) -> TestJudgment {
	TestJudgment::of(TestEnd::Judged(report))
}

fn note(report: TestReport) -> Option<String> {
	judged(report).judgment.note
}

fn passed() -> TestReport {
	TestReport {
		binary_run: 3,
		binary_total: 14,
		passed: true,
		test_passed: 312,
		..TestReport::default()
	}
}

#[test]
fn passed_run_passes_the_project() {
	let judgment = judged(passed()).judgment;
	assert!(judgment.passed());
	assert_eq!(judgment.passed_list, [Subject::Project]);
	assert_eq!(
		judgment.note.as_deref(),
		Some("312 tests, 3 of 14 binaries run")
	);
}

#[test]
fn note_tells_what_a_green_run_did_not_prove() {
	assert_eq!(note(TestReport::default()), None);
	assert_eq!(
		note(TestReport {
			passed: true,
			..TestReport::default()
		})
		.as_deref(),
		Some("0 tests")
	);
	assert_eq!(
		note(TestReport {
			binary_run: 1,
			binary_total: 1,
			passed: true,
			test_skipped: 2,
			..TestReport::default()
		})
		.as_deref(),
		Some("0 tests, 2 ignored, 1 of 1 binaries run")
	);
	assert_eq!(
		note(TestReport {
			binary_run: 0,
			coverage: Some(coverage(COMPLETE)),
			test_passed: 0,
			..passed()
		})
		.as_deref(),
		Some("0 of 14 binaries run, lines 100%")
	);
}

#[test]
fn ignored_input_passes_and_is_told_to_the_caller() {
	let judgment = judged(TestReport {
		unkeyed_input_list: vec![PathBuf::from("src/generated.rs")],
		..passed()
	});
	assert_eq!(
		judgment.unkeyed_input_list,
		[PathBuf::from("src/generated.rs")]
	);
	assert!(judgment.judgment.passed());
	assert_eq!(
		judgment.judgment.note.as_deref(),
		Some(
			"312 tests, 3 of 14 binaries run, not stored: reads src/generated.rs, no input of the check"
		)
	);
}

#[test]
fn passed_run_with_an_error_finding_fails() {
	let judgment = judged(TestReport {
		finding_list: vec![Finding::error("broken")],
		..passed()
	})
	.judgment;
	assert_eq!(judgment.passed_list, []);
	assert_eq!(judgment.failed_list.len(), 1);
}

#[test]
fn failed_run_is_proven_by_a_finding_with_a_path() {
	let failed = |finding_list| {
		judged(TestReport {
			finding_list,
			passed: false,
			..passed()
		})
		.judgment
		.failed_list
		.remove(0)
	};
	assert!(failed(vec![Finding::error("no").at("src/a.rs")]).is_proven);
	assert!(!failed(vec![Finding::error("no")]).is_proven);
	assert!(!failed(vec![Finding::error("no").at("/rust/core.rs")]).is_proven);
	assert!(!failed(vec![Finding::warning("odd").at("src/a.rs")]).is_proven);
	let silent = failed(Vec::new());
	assert!(!silent.is_proven);
	assert_eq!(silent.failure.finding_list, [Finding::error("exit code 1")]);
}

#[test]
fn coverage_under_its_floor_is_never_proven() {
	let judgment = judged(TestReport {
		coverage: Some(coverage(CoverageCount {
			covered: 3,
			total: 4,
		})),
		finding_list: vec![Finding::error("not covered").at("src/a.rs")],
		passed: false,
		..passed()
	})
	.judgment;
	assert!(!judgment.failed_list[0].is_proven);
	assert!(judgment.note.unwrap().ends_with("lines 75.00%"));
}

#[test]
fn end_without_a_verdict_passes_nothing() {
	let broken = |message: &str| {
		let judgment = TestJudgment::of(TestEnd::Broken {
			message: message.to_owned(),
			text: "words".to_owned(),
		})
		.judgment;
		assert_eq!(judgment.passed_list, []);
		assert_eq!(judgment.text, "words");
		let JudgeEnd::Broken(breakage) = judgment.end else {
			panic!("{message}");
		};
		assert_eq!(breakage.message, message);
		breakage.missing_program
	};
	assert_eq!(broken("cargo nextest was killed"), None);
	assert_eq!(
		broken("cannot start cargo-nextest: add it").as_deref(),
		Some("cargo-nextest")
	);
	assert_eq!(
		broken("cannot find llvm-cov; add the llvm-tools").as_deref(),
		Some("llvm-cov")
	);
	let stopped = TestJudgment::of(TestEnd::Stopped(UnfinishedTest::default())).judgment;
	assert_eq!(
		(stopped.end, stopped.passed_list),
		(JudgeEnd::Stopped, Vec::new())
	);
	let known = Finding::error("three: it is bad");
	let late = TestJudgment::of(TestEnd::TimedOut(UnfinishedTest {
		finding_list: vec![known.clone()],
		text: "late".to_owned(),
	}))
	.judgment;
	assert_eq!(late.failure_list()[0].finding_list, [known]);
	assert!(!late.failed_list[0].is_proven);
	assert_eq!(
		(late.end, late.passed_list),
		(JudgeEnd::TimedOut, Vec::new())
	);
	assert_eq!(late.text, "late");
}
