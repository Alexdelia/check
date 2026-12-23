use std::collections::BTreeSet;

use finding::Finding;

use crate::coverage_verdict::CoverageVerdict;
use crate::finished_report::ReportPart;
use crate::selection::Choice;
use crate::test_event::TestGroup;
use crate::test_execution::TestExecution;

pub(crate) fn report_text(part: &ReportPart<'_>) -> String {
	let mut section_list = vec![build_text(part.built_set), selection_text(part.choice_list)];
	if let Some(execution) = part.execution {
		section_list.push(count_text(execution));
		section_list.extend(failure_text_list(execution));
		if !execution.passed {
			section_list.push(finding_text(&part.failure_list));
			section_list.push(format!(
				"cargo nextest\n{text}",
				text = execution.nextest_text
			));
		}
	}
	section_list.extend(part.coverage.map(coverage_text));
	section_list.extend(part.note_list.iter().cloned());
	let mut text = section_list.join("\n\n");
	text.push('\n');
	text
}

fn build_text(built_set: &BTreeSet<String>) -> String {
	if built_set.is_empty() {
		return "built: nothing, every package was fresh".to_owned();
	}
	format!(
		"built ({count}): {name_list}",
		count = built_set.len(),
		name_list = built_set
			.iter()
			.map(String::as_str)
			.collect::<Vec<_>>()
			.join(", ")
	)
}

fn count_text(execution: &TestExecution) -> String {
	format!(
		"tests: {passed} passed, {failed} failed, {ignored} ignored",
		failed = execution.log.sum(TestGroup::failed),
		ignored = execution.log.sum(|group| group.ignored),
		passed = execution.log.sum(|group| group.passed)
	)
}

fn coverage_text(verdict: &CoverageVerdict) -> String {
	verdict
		.report
		.metric_list()
		.into_iter()
		.map(|metric| metric.text)
		.chain(
			verdict
				.finding_list
				.iter()
				.filter(|finding| finding.path.is_some())
				.map(line_text),
		)
		.fold("coverage:".to_owned(), |text, line| {
			format!("{text}\n  {line}")
		})
}

fn failure_text_list(execution: &TestExecution) -> Vec<String> {
	execution
		.log
		.group_list()
		.flat_map(|(group, tests)| {
			tests.failure_list.iter().map(move |failed| {
				format!(
					"FAILED {group} {name} ({second:.3} s)\n{output}",
					name = failed.name,
					output = failed.output.trim_matches('\n'),
					second = failed.second
				)
			})
		})
		.collect()
}

fn finding_text(finding_list: &[Finding]) -> String {
	finding_list
		.iter()
		.map(line_text)
		.collect::<Vec<_>>()
		.join("\n")
}

fn line_text(finding: &Finding) -> String {
	let place = finding
		.path
		.iter()
		.map(|path| path.display().to_string())
		.chain(finding.line.map(|line| line.to_string()))
		.chain(finding.column.map(|column| column.to_string()))
		.fold(String::new(), |known, part| format!("{known}{part}:"));
	let separator = if place.is_empty() { "" } else { " " };
	format!("{place}{separator}{message}", message = finding.message)
}

fn selection_text(choice_list: &[Choice<'_>]) -> String {
	let run_count = choice_list
		.iter()
		.filter(|choice| choice.is_selected())
		.count();
	choice_list
		.iter()
		.map(|choice| {
			format!(
				"{verb} {id}: {reason}",
				id = choice.binary.id,
				reason = choice.reason.text(),
				verb = if choice.is_selected() { "run " } else { "keep" }
			)
		})
		.fold(
			format!(
				"test binaries to run: {run_count} of {total}",
				total = choice_list.len()
			),
			|text, line| format!("{text}\n  {line}"),
		)
}
