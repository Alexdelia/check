use std::path::PathBuf;

use finding::{Finding, Severity};
use rust::{CoverageReport, TestEnd, TestReport};
use verdict::{Breakage, FailedUnit, Failure, JudgeEnd, Judgment, Subject};

use crate::breakage::broken;
use crate::finding_rule::has_project_path;
use crate::missing_program::missing_program;
use crate::test_note::test_note;
use crate::unit_failure::unexplained;

const TEST_FAILED_CODE: i32 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TestJudgment {
	pub ignored_input_list: Vec<PathBuf>,
	pub judgment: Judgment,
}

impl TestJudgment {
	pub(crate) const fn broken(breakage: Breakage, text: String) -> Self {
		Self::without_verdict(JudgeEnd::Broken(breakage), text)
	}

	pub(crate) fn of(end: TestEnd) -> Self {
		match end {
			TestEnd::Broken { message, text } => Self::broken(
				Breakage {
					missing_program: missing_program(&message),
					..broken(message)
				},
				text,
			),
			TestEnd::Judged(report) => Self::reported(report),
			TestEnd::Stopped => Self::without_verdict(JudgeEnd::Stopped, String::new()),
			TestEnd::TimedOut { text } => Self::without_verdict(JudgeEnd::TimedOut, text),
		}
	}

	fn reported(report: TestReport) -> Self {
		let note = test_note(&report);
		let has_error = report.finding_list.iter().any(is_error);
		let (failed_list, passed_list) = if report.passed && !has_error {
			(Vec::new(), vec![Subject::Project])
		} else {
			(vec![failed_unit(&report)], Vec::new())
		};
		Self {
			ignored_input_list: report.ignored_input_list,
			judgment: Judgment {
				end: JudgeEnd::Judged,
				failed_list,
				note,
				passed_list,
				text: report.text,
			},
		}
	}

	const fn without_verdict(end: JudgeEnd, text: String) -> Self {
		Self {
			ignored_input_list: Vec::new(),
			judgment: Judgment {
				end,
				failed_list: Vec::new(),
				note: None,
				passed_list: Vec::new(),
				text,
			},
		}
	}
}

fn failed_unit(report: &TestReport) -> FailedUnit {
	let is_covered = report.coverage.as_ref().is_none_or(CoverageReport::passed);
	let is_proven = is_covered
		&& report.ignored_input_list.is_empty()
		&& report
			.finding_list
			.iter()
			.any(|finding| is_error(finding) && has_project_path(finding));
	let finding_list = if report.finding_list.is_empty() {
		vec![unexplained(&report.text, TEST_FAILED_CODE)]
	} else {
		report.finding_list.clone()
	};
	FailedUnit {
		failure: Failure {
			finding_list,
			text: report.text.clone(),
		},
		is_proven,
		subject: Subject::Project,
	}
}

fn is_error(finding: &Finding) -> bool {
	finding.severity == Severity::Error
}
