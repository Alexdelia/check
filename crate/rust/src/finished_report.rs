use std::collections::BTreeSet;
use std::path::PathBuf;

use finding::Finding;

use crate::TestReport;
use crate::coverage_verdict::CoverageVerdict;
use crate::report_text::report_text;
use crate::selection::Choice;
use crate::test_event::TestGroup;
use crate::test_execution::TestExecution;

pub(crate) struct ReportPart<'part> {
	pub built_set: &'part BTreeSet<String>,
	pub choice_list: &'part [Choice<'part>],
	pub coverage: Option<&'part CoverageVerdict>,
	pub execution: Option<&'part TestExecution>,
	pub failure_list: Vec<Finding>,
	pub ignored_input_list: &'part [PathBuf],
	pub note_list: &'part [String],
}

pub(crate) fn finished_report(part: &ReportPart<'_>) -> TestReport {
	let count = |count: fn(&TestGroup) -> u64| part.execution.map_or(0, |done| done.log.sum(count));
	TestReport {
		binary_run: part
			.choice_list
			.iter()
			.filter(|choice| choice.is_selected())
			.count(),
		binary_total: part.choice_list.len(),
		coverage: part.coverage.map(|verdict| verdict.report),
		finding_list: part
			.failure_list
			.iter()
			.chain(
				part.coverage
					.iter()
					.flat_map(|verdict| &verdict.finding_list),
			)
			.cloned()
			.collect(),
		ignored_input_list: part.ignored_input_list.to_vec(),
		passed: part.execution.is_none_or(|done| done.passed)
			&& part.coverage.is_none_or(|verdict| verdict.report.passed()),
		test_failed: count(TestGroup::failed),
		test_passed: count(|group| group.passed),
		test_skipped: count(|group| group.ignored),
		text: report_text(part),
	}
}
