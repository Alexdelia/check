use std::collections::BTreeSet;

use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::truth::{PlainEnd, PlainVerdict};

pub(crate) fn judged_beside(difference: Difference, flaky_set: &BTreeSet<String>) -> Difference {
	let is_stored_blame = difference.is_stored
		&& matches!(
			difference.kind,
			DifferenceKind::FalseFail | DifferenceKind::FalseTest
		);
	if !is_stored_blame || difference.test.is_empty() {
		return difference;
	}
	let kept: Vec<String> = difference
		.test
		.iter()
		.filter(|test| !flaky_set.contains(*test))
		.cloned()
		.collect();
	if kept.is_empty() {
		return other_kind(
			difference,
			DifferenceKind::Unsteady,
			"the plain command fails there at random",
		);
	}
	Difference {
		test: kept,
		..difference
	}
}

fn other_kind(difference: Difference, kind: DifferenceKind, reason: &str) -> Difference {
	Difference {
		detail: format!(
			"{reason}; looked like {known}: {detail}",
			detail = difference.detail,
			known = difference.kind.text()
		),
		kind,
		..difference
	}
}

pub(crate) fn steady(
	difference: Difference,
	same_list: &[PlainEnd],
	fresh: Option<&PlainEnd>,
) -> Difference {
	let every_end = || same_list.iter().chain(fresh);
	if let Some(reason) = every_end().find_map(|end| match &end.verdict {
		PlainVerdict::Broken(reason) => Some(reason),
		PlainVerdict::Failed | PlainVerdict::Passed => None,
	}) {
		return other_kind(difference, DifferenceKind::BrokenTool, reason);
	}
	let first = same_list.first().map(|end| &end.verdict);
	if same_list.iter().any(|end| Some(&end.verdict) != first) {
		return other_kind(
			difference,
			DifferenceKind::FlakyTruth,
			"the same command gave 2 verdicts",
		);
	}
	if fresh.is_some_and(|end| Some(&end.verdict) != first) {
		return other_kind(
			difference,
			DifferenceKind::StaleTruth,
			"another verdict from nothing",
		);
	}
	let kept: Vec<String> = difference
		.test
		.iter()
		.filter(|test| {
			let mut end_list = every_end();
			if difference.kind == DifferenceKind::FalseTest {
				!end_list.any(|end| end.failed.contains(test))
			} else if difference.kind == DifferenceKind::MissedTest {
				end_list.all(|end| end.failed.contains(test))
			} else {
				true
			}
		})
		.cloned()
		.collect();
	if kept.is_empty() && !difference.test.is_empty() {
		return other_kind(
			difference,
			DifferenceKind::FlakyTruth,
			"not the same failing tests in each run",
		);
	}
	Difference {
		test: kept,
		..difference
	}
}
