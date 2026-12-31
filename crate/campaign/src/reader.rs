use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const NEXTEST_FAILED_COUNT_LIST: [&str; 3] = [" failed", " timed out", " exec failed"];
const NEXTEST_FINE_LIST: [&str; 12] = [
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
	"TRY",
];
const OWN_REPORT_START: &str = "test binaries to run:";

const LOADING: &str = "loading ";
const SUMMARY_HEAD: &str = " short test summary info ";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reader {
	Bats,
	Cargo,
	DartJson,
	#[default]
	Exit,
	Nextest,
	Pytest,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Reading {
	pub failed: Vec<String>,
	pub failed_count: Option<u64>,
	pub test_count: Option<u64>,
}

impl Reader {
	pub(crate) fn read(self, text: &str) -> Reading {
		match self {
			Self::Bats => bats(text),
			Self::Cargo => cargo(text),
			Self::DartJson => dart_json(text),
			Self::Exit => Reading::default(),
			Self::Nextest => nextest(text),
			Self::Pytest => pytest(text),
		}
	}

	pub(crate) fn read_log(self, text: &str) -> Reading {
		if text.contains(OWN_REPORT_START) {
			own_report(text)
		} else {
			self.read(text)
		}
	}
}

impl Reading {
	fn new<F>(failed: F, test_count: Option<u64>) -> Self
	where
		F: Iterator<Item = String>,
	{
		let mut sorted: Vec<String> = failed.collect();
		sorted.sort_unstable();
		Self {
			failed: sorted,
			failed_count: None,
			test_count,
		}
	}
}

fn bats(text: &str) -> Reading {
	let failed = text.lines().filter_map(|line| {
		line.strip_prefix("not ok ")
			.and_then(|rest| rest.split_once(' '))
			.map(|(_, name)| name)
			.or_else(|| line.strip_prefix(" \u{2717} "))
			.map(|name| without_duration(name).to_owned())
	});
	let line_count = text
		.lines()
		.filter(|line| {
			line.strip_prefix("not ")
				.unwrap_or(line)
				.strip_prefix("ok ")
				.is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_digit()))
		})
		.count();
	let pretty = text
		.lines()
		.filter_map(|line| counted(line, " tests, "))
		.reduce(u64::saturating_add);
	Reading::new(
		failed,
		pretty.or_else(|| u64::try_from(line_count).ok().filter(|count| *count > 0)),
	)
}

fn cargo(text: &str) -> Reading {
	let failed = text.lines().filter_map(|line| {
		line.strip_prefix("test ")
			.and_then(|rest| rest.split_once(" ... FAILED"))
			.map(|(name, _)| name.to_owned())
	});
	let count = text
		.lines()
		.filter_map(|line| line.strip_prefix("test result: "))
		.map(|line| {
			[" passed", " failed"]
				.iter()
				.filter_map(|word| number_before(line, word))
				.sum::<u64>()
		})
		.reduce(u64::saturating_add);
	Reading::new(failed, count)
}

fn counted(line: &str, word: &str) -> Option<u64> {
	let (count, _) = line.split_once(word)?;
	count.trim().parse().ok()
}

fn dart_json(text: &str) -> Reading {
	let mut name_map: BTreeMap<u64, String> = BTreeMap::new();
	let mut failed = Vec::new();
	let mut done_count = None;
	for event in text
		.lines()
		.filter_map(|line| serde_json::from_str::<Value>(line).ok())
	{
		let kind = event.get("type").and_then(Value::as_str);
		if kind == Some("testStart") {
			let started = event.get("test");
			let id = started
				.and_then(|found| found.get("id"))
				.and_then(Value::as_u64);
			let name = started
				.and_then(|found| found.get("name"))
				.and_then(Value::as_str);
			name_map.extend(id.zip(name.map(without_folder)));
		}
		let is_hidden = event.get("hidden").and_then(Value::as_bool) == Some(true);
		if kind != Some("testDone") {
			continue;
		}
		let is_failed = event.get("result").and_then(Value::as_str) != Some("success");
		if is_failed {
			let id = event.get("testID").and_then(Value::as_u64);
			failed.push(
				id.and_then(|found| name_map.get(&found))
					.cloned()
					.unwrap_or_else(|| "a test without a name".to_owned()),
			);
		}
		if !is_hidden {
			done_count = Some(done_count.unwrap_or(0_u64).saturating_add(1));
		}
	}
	Reading::new(failed.into_iter(), done_count)
}

fn is_nextest_failure(status: &str) -> bool {
	let word = status.split(' ').next().unwrap_or_default();
	!word.is_empty()
		&& !word.contains(|letter: char| letter.is_ascii_lowercase())
		&& !NEXTEST_FINE_LIST.contains(&word)
}

fn nextest(text: &str) -> Reading {
	let failed: BTreeSet<(&str, &str)> = text
		.lines()
		.filter_map(|line| {
			let (status, rest) = line.trim_start().split_once(" [")?;
			let (_, named) = rest.split_once("] ")?;
			let mut word_list = named.rsplit(' ');
			let name = word_list.next()?;
			let binary = word_list.next()?;
			is_nextest_failure(status).then_some((binary, name))
		})
		.collect();
	let summary = text
		.lines()
		.find(|line| line.trim_start().starts_with("Summary ["));
	let count = summary.and_then(|line| {
		number_before(line, " tests run").or_else(|| number_before(line, " test run"))
	});
	Reading {
		failed_count: summary.map(|line| {
			NEXTEST_FAILED_COUNT_LIST
				.iter()
				.filter_map(|word| number_before(line, word))
				.sum()
		}),
		..Reading::new(failed.into_iter().map(|(_, name)| name.to_owned()), count)
	}
}

fn number_before(line: &str, word: &str) -> Option<u64> {
	let (before, _) = line.split_once(word)?;
	before
		.rsplit(|character: char| !character.is_ascii_digit())
		.next()?
		.parse()
		.ok()
}

fn own_report(text: &str) -> Reading {
	let failed = text.lines().filter_map(|line| {
		let (named, _) = line.strip_prefix("FAILED ")?.rsplit_once(" (")?;
		named.split_once(' ').map(|(_, name)| name.to_owned())
	});
	let count = text
		.lines()
		.filter_map(|line| line.strip_prefix("tests: "))
		.map(|line| {
			[" passed", " failed"]
				.iter()
				.filter_map(|word| number_before(line, word))
				.sum::<u64>()
		})
		.reduce(u64::saturating_add);
	Reading::new(failed, count.or(Some(0)))
}

fn pytest(text: &str) -> Reading {
	let mut failed = Vec::new();
	let mut count = None;
	let mut is_summary = false;
	for line in text.lines() {
		let is_title = line.starts_with('=');
		if is_title && line.contains(" in ") {
			let line_count = [" passed", " failed", " xfailed", " xpassed"]
				.iter()
				.filter_map(|word| number_before(line, word))
				.sum::<u64>();
			count = Some(line_count.saturating_add(count.unwrap_or(0)));
		}
		if is_title {
			is_summary = line.contains(SUMMARY_HEAD);
		}
		if is_summary {
			failed.extend(
				line.strip_prefix("FAILED ")
					.or_else(|| line.strip_prefix("ERROR "))
					.map(|rest| rest.split(" - ").next().unwrap_or(rest).to_owned()),
			);
		}
	}
	Reading::new(failed.into_iter(), count)
}

fn without_folder(name: &str) -> String {
	match (name.strip_prefix(LOADING), name.rsplit_once("/repo/")) {
		(Some(_), Some((_, path))) => format!("{LOADING}{path}"),
		(Some(_) | None, Some(_) | None) => name.to_owned(),
	}
}

fn without_duration(name: &str) -> &str {
	name.rsplit_once(" in ")
		.filter(|(_, rest)| rest.ends_with("ms") || rest.ends_with("sec"))
		.map_or(name, |(bare, _)| bare)
		.trim_end()
}
