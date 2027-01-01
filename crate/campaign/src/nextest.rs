use std::collections::BTreeSet;

use crate::number_before::number_before;
use crate::reader::Reading;

const FAILED_COUNT_LIST: [&str; 3] = [" failed", " timed out", " exec failed"];
const FINE_LIST: [&str; 12] = [
	"DELAY",
	"FLAKY",
	"LEAK",
	"PASS",
	"RETRY",
	"SETUP",
	"SKIP",
	"SLOW",
	"START",
	"TERMINATING",
	"TIMEOUT-PASS",
	"TMPASS",
];
const RUN_HEAD: &str = "Nextest run ID ";
const SUMMARY_HEAD: &str = "Summary [";
const TRY: &str = "TRY ";

fn below_summary(text: &str) -> Vec<&str> {
	let mut is_below = false;
	text.lines()
		.filter(|line| {
			let bare = line.trim_start();
			let is_summary = bare.starts_with(SUMMARY_HEAD);
			is_below = is_summary || (is_below && !bare.starts_with(RUN_HEAD));
			is_below && !is_summary
		})
		.collect()
}

fn failing(line: &str) -> Option<(&str, &str)> {
	let (status, rest) = line.trim_start().split_once(" [")?;
	let (time, named) = rest.split_once("] ")?;
	let mut word_list = named.rsplit(' ');
	let name = word_list.next()?;
	let binary = word_list.next()?;
	(is_time(time) && is_failure(status)).then_some((binary, name))
}

fn is_failure(status: &str) -> bool {
	let word = status.split(' ').next().unwrap_or_default();
	!word.is_empty()
		&& !word.contains(|letter: char| letter.is_ascii_lowercase())
		&& !FINE_LIST.contains(&word)
}

fn is_time(text: &str) -> bool {
	text.trim_start()
		.strip_suffix('s')
		.is_some_and(|second| second.parse::<f64>().is_ok())
}

fn last_try(line: &str) -> &str {
	let bare = line.trim_start();
	bare.strip_prefix(TRY)
		.and_then(|rest| rest.split_once(' '))
		.map_or(bare, |(_, status)| status)
}

pub(crate) fn nextest(text: &str) -> Reading {
	let summary_list: Vec<&str> = text
		.lines()
		.filter(|line| line.trim_start().starts_with(SUMMARY_HEAD))
		.collect();
	let failed: BTreeSet<(&str, &str)> = if summary_list.is_empty() {
		text.lines()
			.filter(|line| !line.trim_start().starts_with(TRY))
			.filter_map(failing)
			.collect()
	} else {
		below_summary(text)
			.into_iter()
			.map(last_try)
			.filter_map(failing)
			.collect()
	};
	let test_count = summary_list
		.iter()
		.filter_map(|line| {
			number_before(line, " tests run").or_else(|| number_before(line, " test run"))
		})
		.reduce(u64::saturating_add);
	let failed_count = summary_list
		.iter()
		.map(|line| {
			FAILED_COUNT_LIST
				.iter()
				.filter_map(|word| number_before(line, word))
				.sum::<u64>()
		})
		.reduce(u64::saturating_add);
	Reading {
		failed_count,
		..Reading::new(
			failed.into_iter().map(|(_, name)| name.to_owned()),
			test_count,
		)
	}
}
