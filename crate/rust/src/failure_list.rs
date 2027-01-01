use std::path::PathBuf;

use finding::Finding;

use crate::failure_cause::FailureCauseMap;
use crate::failure_finding::{ProjectFolder, failure_finding};
use crate::selection::Choice;
use crate::test_event::TestLog;
use crate::test_execution::TestExecution;

const DETAIL_LINE_LIMIT: usize = 6;

pub(crate) fn failure_list(
	execution: &TestExecution,
	selected_list: &[&Choice<'_>],
	folder: ProjectFolder<'_>,
) -> Vec<Finding> {
	if execution.passed {
		return Vec::new();
	}
	let mut finding_list =
		failed_test_list(&execution.log, &execution.cause_map, selected_list, folder);
	finding_list.extend(unfinished_list(execution, selected_list));
	finding_list.sort_by(|left, right| place(left).cmp(&place(right)));
	if finding_list.is_empty() {
		finding_list.push(unnamed_failure(&execution.nextest_text));
	}
	finding_list
}

fn binary_list(selected_list: &[&Choice<'_>], group: &str) -> Vec<String> {
	selected_list
		.iter()
		.filter(|choice| choice.binary.group() == group)
		.map(|choice| choice.binary.id.clone())
		.collect()
}

pub(crate) fn failed_test_list(
	log: &TestLog,
	cause_map: &FailureCauseMap,
	selected_list: &[&Choice<'_>],
	folder: ProjectFolder<'_>,
) -> Vec<Finding> {
	log.group_list()
		.flat_map(|(name, group)| {
			let binary_list = binary_list(selected_list, name);
			group.failure_list.iter().map(move |failed| {
				let known = binary_list.iter().find_map(|binary| {
					cause_map
						.get(&(binary.clone(), failed.name.clone()))
						.map(|cause| (binary, cause))
				});
				let binary =
					known.map_or_else(|| binary_list.first().unwrap_or(name), |(binary, _)| binary);
				failure_finding(failed, binary, known.map(|(_, cause)| cause), folder)
			})
		})
		.collect()
}

fn place(finding: &Finding) -> (Option<&PathBuf>, Option<u32>, &str) {
	(finding.path.as_ref(), finding.line, &finding.message)
}

fn unfinished_list(execution: &TestExecution, selected_list: &[&Choice<'_>]) -> Vec<Finding> {
	execution
		.log
		.group_list()
		.filter(|named| !named.1.is_complete())
		.map(|(name, group)| {
			let binary = binary_list(selected_list, name)
				.into_iter()
				.next()
				.unwrap_or_else(|| name.clone());
			Finding::error(format!(
				"only {ended} of {expected} tests ended",
				ended = group.ended(),
				expected = group.expected()
			))
			.coded(binary)
		})
		.collect()
}

fn unnamed_failure(nextest_text: &str) -> Finding {
	let line_list: Vec<&str> = nextest_text
		.lines()
		.map(str::trim)
		.skip_while(|line| !line.starts_with("error"))
		.filter(|line| !line.is_empty())
		.take(DETAIL_LINE_LIMIT)
		.collect();
	Finding::error("cargo nextest failed before every test ran").detailed(line_list.join("\n"))
}
