use std::collections::BTreeSet;

use crate::answer::{Answer, AnsweredCheck, NameSource, Status};
use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;

pub(crate) fn answered<'answer>(
	answer: &'answer Answer,
	name: Option<&str>,
) -> Option<&'answer AnsweredCheck> {
	answer
		.check
		.iter()
		.find(|check| Some(check.name.as_str()) == name)
}

pub(crate) fn excused(
	difference: Difference,
	unrepeated: &[String],
	flaky_set: &BTreeSet<String>,
) -> Difference {
	let (gone, kept): (Vec<String>, Vec<String>) = difference
		.test
		.iter()
		.cloned()
		.partition(|test| unrepeated.contains(test) && flaky_set.contains(test));
	if gone.is_empty() {
		return difference;
	}
	if !kept.is_empty() {
		return Difference {
			test: kept,
			..difference
		};
	}
	Difference {
		detail: format!(
			"the plain command fails there at random; looked like {known}: {detail}",
			detail = difference.detail,
			known = difference.kind.text()
		),
		kind: DifferenceKind::Unsteady,
		..difference
	}
}

pub(crate) const fn is_fresh_blame(difference: &Difference) -> bool {
	!difference.is_stored
		&& matches!(
			difference.kind,
			DifferenceKind::FalseFail | DifferenceKind::FalseTest
		)
}

pub(crate) fn unrepeated(difference: &Difference, forced: &Answer) -> Vec<String> {
	let judged = answered(forced, difference.check.as_deref()).filter(|check| {
		is_fresh_blame(difference)
			&& !check.cached
			&& matches!(check.status, Status::Failed | Status::Passed)
	});
	let Some(check) = judged else {
		return Vec::new();
	};
	difference
		.test
		.iter()
		.filter(|test| check.named_count(test, NameSource::FindingOrLog) == 0)
		.cloned()
		.collect()
}
