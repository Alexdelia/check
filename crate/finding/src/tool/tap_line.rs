use std::sync::LazyLock;

use crate::matcher::{Matcher, group};

const BAIL: &str = "Bail out!";
const ESCAPE: char = '\\';
const MARK: char = '#';
const MARK_OF_A_FAILURE_LIST: [&str; 2] = ["# FAILED", "# WARNED"];
const SKIP: &str = "skip";
const TODO: &str = "todo";
const VERSION: &str = "TAP version ";

static PLAN: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^1\.\.(?P<count>[0-9]+)\s*(?:#\s*(?P<remark>.*))?$"));
static TEST: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?P<failed>not )?ok\b(?:\s+(?P<number>[0-9]+)(?:\s|$))?",
		r"(?:\s*-(?:\s|$))?\s*(?P<text>.*?)\s*$",
	))
});

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TapResult {
	Failed,
	Passed,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum TapLine<'text> {
	Bail(&'text str),
	Plan {
		count: usize,
		skipped: Option<&'text str>,
	},
	Test {
		name: &'text str,
		number: Option<usize>,
		result: TapResult,
	},
}

impl<'text> TapLine<'text> {
	fn plan(line: &'text str) -> Option<Self> {
		let captures = PLAN.capture(line)?;
		let count: usize = group(&captures, "count")?.parse().ok()?;
		let skipped = group(&captures, "remark")
			.map(str::trim)
			.filter(|remark| count == 0 && !remark.is_empty())
			.map(skip_reason);
		Some(Self::Plan { count, skipped })
	}

	pub(crate) fn read(line: &'text str) -> Option<Self> {
		if let Some(reason) = line.trim_start().strip_prefix(BAIL) {
			return Some(Self::Bail(reason.trim()));
		}
		if line.starts_with(|first: char| first.is_ascii_digit()) {
			return Self::plan(line);
		}
		if line.starts_with("ok") || line.starts_with("not ok") {
			return Self::test(line);
		}
		None
	}

	fn test(line: &'text str) -> Option<Self> {
		let captures = TEST.capture(line)?;
		let text = group(&captures, "text").unwrap_or_default();
		let (name, is_forgiven) = split_directive(text);
		let is_failed = group(&captures, "failed").is_some() && !is_forgiven;
		Some(Self::Test {
			name: without_failed_mark(name),
			number: group(&captures, "number").map(|digits| digits.parse().unwrap_or(usize::MAX)),
			result: if is_failed {
				TapResult::Failed
			} else {
				TapResult::Passed
			},
		})
	}
}

#[must_use]
pub fn is_good_tap_result(line: &str) -> bool {
	is_tap_result(line) && !tells_failure(line.trim_start())
}

#[must_use]
pub fn is_tap_result(line: &str) -> bool {
	let text = line.trim_start();
	text.starts_with(VERSION) || TapLine::read(text).is_some()
}

fn is_word(text: &str, word: &str) -> bool {
	without_word(text, word)
		.is_some_and(|rest| !rest.starts_with(|next: char| next.is_alphanumeric() || next == '_'))
}

fn skip_reason(remark: &str) -> &str {
	without_word(remark, SKIP).map_or(remark, |rest| {
		rest.trim_start_matches(|letter: char| !letter.is_whitespace())
			.trim()
	})
}

fn split_directive(text: &str) -> (&str, bool) {
	let mut is_escaped = false;
	for (position, letter) in text.char_indices() {
		if letter == MARK
			&& !is_escaped
			&& let Some((name, rest)) = text.split_at_checked(position)
		{
			let directive = rest.trim_start_matches(MARK).trim_start();
			if is_word(directive, SKIP) || is_word(directive, TODO) {
				return (name.trim_end(), true);
			}
		}
		is_escaped = letter == ESCAPE && !is_escaped;
	}
	(text, false)
}

fn tells_failure(line: &str) -> bool {
	line.starts_with(BAIL)
		|| TEST.capture(line).is_some_and(|captures| {
			let (_, is_forgiven) = split_directive(group(&captures, "text").unwrap_or_default());
			group(&captures, "failed").is_some() && !is_forgiven
		})
}

pub(crate) fn without_failed_mark(name: &str) -> &str {
	MARK_OF_A_FAILURE_LIST
		.iter()
		.find_map(|&mark| name.strip_suffix(mark))
		.map_or(name, str::trim_end)
}

fn without_word<'text>(text: &'text str, word: &str) -> Option<&'text str> {
	let (start, rest) = text.split_at_checked(word.len())?;
	start.eq_ignore_ascii_case(word).then_some(rest)
}
