use std::collections::BTreeSet;

use crate::difference::{Difference, LATE};
use crate::difference_kind::DifferenceKind;
use crate::plain_verdict::PlainVerdict;
use crate::truth::PlainEnd;

pub(crate) fn changing_set(same_list: &[PlainEnd]) -> BTreeSet<String> {
	let judged_list: Vec<&PlainEnd> = same_list
		.iter()
		.filter(|end| end.verdict.is_judged() && end.unread_count == 0)
		.collect();
	judged_list
		.iter()
		.flat_map(|end| &end.failed)
		.filter(|test| !judged_list.iter().all(|end| end.failed.contains(test)))
		.cloned()
		.collect()
}

pub(crate) fn judged_beside(difference: Difference, flaky_set: &BTreeSet<String>) -> Difference {
	if !is_stored_blame(&difference) {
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

pub(crate) const fn is_stored_blame(difference: &Difference) -> bool {
	difference.is_stored
		&& !difference.test.is_empty()
		&& matches!(
			difference.kind,
			DifferenceKind::FalseFail | DifferenceKind::FalseTest
		)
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

const fn is_about_ok(kind: DifferenceKind) -> bool {
	matches!(
		kind,
		DifferenceKind::EndlessPass | DifferenceKind::WrongPass
	)
}

pub(crate) fn steady(
	difference: Difference,
	same_list: &[PlainEnd],
	fresh: Option<&PlainEnd>,
) -> Difference {
	let every_end = || same_list.iter().chain(fresh);
	if let Some(reason) = every_end().find_map(|end| trouble(difference.kind, end)) {
		return other_kind(difference, DifferenceKind::BrokenTool, reason);
	}
	let is_green = |end: &PlainEnd| end.verdict == PlainVerdict::Passed;
	let first = same_list.first().map(is_green);
	if same_list.iter().any(|end| Some(is_green(end)) != first) {
		return other_kind(
			difference,
			DifferenceKind::FlakyTruth,
			"the same command gave 2 verdicts",
		);
	}
	if fresh.is_some_and(|end| Some(is_green(end)) != first) {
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

fn trouble(kind: DifferenceKind, end: &PlainEnd) -> Option<&str> {
	match &end.verdict {
		PlainVerdict::Broken(reason) => Some(reason),
		PlainVerdict::Late if !is_about_ok(kind) => Some(LATE),
		PlainVerdict::Failed | PlainVerdict::Late | PlainVerdict::Passed => None,
	}
}
