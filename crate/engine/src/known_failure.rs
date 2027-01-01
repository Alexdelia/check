use std::collections::BTreeSet;

use once::Key;
use plan::ReadyCheck;
use verdict::Failure;

use crate::check_end::{CheckEnd, Verdict, Warning, joined, left_out_of};

pub(crate) fn with_failure_list<'failure, L>(failure_list: L, end: CheckEnd) -> CheckEnd
where
	L: IntoIterator<Item = &'failure Failure>,
{
	let known_list: Vec<&Failure> = failure_list.into_iter().collect();
	if known_list.is_empty() {
		return end;
	}
	let stopped = match &end.verdict {
		Verdict::NotRun(reason) => Some(Warning::new(format!("{reason}: the rest was not judged"))),
		Verdict::Broken(_) | Verdict::Failed | Verdict::Passed | Verdict::Skipped(_) => None,
	};
	CheckEnd {
		finding_list: known_list
			.iter()
			.flat_map(|failure| failure.finding_list.iter().cloned())
			.chain(end.finding_list)
			.collect(),
		left_out: left_out_of(known_list.iter().copied()).with(end.left_out),
		text: joined(
			known_list
				.iter()
				.map(|failure| failure.text.as_str())
				.chain([end.text.as_str()]),
		),
		verdict: match end.verdict {
			Verdict::NotRun(_) | Verdict::Passed => Verdict::Failed,
			verdict @ (Verdict::Broken(_) | Verdict::Failed | Verdict::Skipped(_)) => verdict,
		},
		warning_list: end.warning_list.into_iter().chain(stopped).collect(),
		..end
	}
}

pub(crate) fn with_stored_failure(
	ready: &ReadyCheck,
	judged_now: &BTreeSet<Key>,
	end: CheckEnd,
) -> CheckEnd {
	if ready.failed_list.is_empty() {
		return end;
	}
	let failure_list = ready.failed_list.iter().map(|stored| &stored.failure);
	CheckEnd {
		shows_stored: ready
			.failed_list
			.iter()
			.any(|stored| !judged_now.contains(&stored.key)),
		..with_failure_list(failure_list, end)
	}
}
