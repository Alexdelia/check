use std::sync::LazyLock;

use crate::guess::line_message::is_telling;
use crate::matcher::Matcher;

const BAD_PART_LIST: &[&str] = &[
	"broken",
	"cannot",
	"crash",
	"denied",
	"error",
	"fail",
	"fatal",
	"incorrect",
	"invalid",
	"mismatch",
	"missing",
	"n't",
	"panic",
	"reformat",
	"refused",
	"unexpected",
	"unformatted",
	"warn",
	"would",
];
const BAD_WORD_LIST: &[&str] = &[
	"changed",
	"diff",
	"differ",
	"different",
	"differs",
	"fault",
	"not",
	"require",
	"requires",
	"unable",
	"undefined",
	"unused",
];
const COMMAND_START_LIST: &[&str] = &["+ ", "++ ", "$ "];

static EXIT: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"\bexit(?:ed with)? (?:code|status)\b"));
static HINT: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"^\s*=?\s*(?:help|hint|note): "));
static RESULT: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^test result: |^test .+ \.\.\. |^failures:$|^-{4} .* -{4}$",
		r"|^[=_!]{3,} .* [=_!]{3,}$",
	))
});
static SUMMARY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^\W*(?i:(?:found|total|formatted|checked|fixed|ran) )?[0-9]+ (?:[\w-]+ ){0,3}",
		r"(?i:error|warning|problem|issue|file|failure|finding|diagnostic|violation|test|check|info)",
		r"|^error: (?:aborting due to|could not compile|test failed, to rerun|[Rr]ecipe .* failed)",
		r"|^make(?:\[[0-9]+\])?: \*\*\* ",
		r"|^(?:Some errors have detailed explanations|For more information about)|^FAILED \(",
		r"|^[0-9:]+ \+[0-9]+(?: [~-][0-9]+)*: ",
		r"|^Your code has been rated at|^(?:Run|Try|Use) |^Total .*[0-9]$",
	))
});
static COUNT: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"(?i)\b(?:no|without|[0-9]+) (?:\w+ )?",
		r"(?:errors?|warnings?|problems?|issues?|violations?|failures?|findings?|failed|failing)\b",
		r"|\b(?:errors?|warnings?|failures?|undefined)(?: found)?\s*[:=]\s*[0-9]+\b",
	))
});
static FINE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"(?i)^\W*(?:ok|pass(?:ed)?|success|successful|successfully|unchanged|up to date|no issues.*)\W*$",
		r"|\.{3}\s*(?:ok|passed|done)\W*$|\b100%\W*$",
	))
});
static GOOD: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"(?i)^\W*(?:ok|pass(?:ed)?|done|success|successful|successfully|unchanged|up to date",
		r"|no issues.*)\W*$",
	))
});
static LOG_LEAD: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\W*(?:[0-9][0-9TZ:.,+ -]*\W*)?(?:INFO|DEBUG|TRACE)\b"));
static WORK_LEAD: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"^\W*[A-Za-z][a-z]+ing\b"));

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaceTone {
	Fine,
	Log,
	Telling,
}

pub(crate) fn is_bad(text: &str) -> bool {
	holds_bad_word(text) && holds_bad_word(&COUNT.replace(text, ""))
}

pub(crate) fn is_chatter(line: &str) -> bool {
	is_remark(line) || EXIT.fits(line)
}

pub(crate) fn is_command(line: &str) -> bool {
	COMMAND_START_LIST
		.iter()
		.any(|start| line.starts_with(start))
}

pub(crate) fn is_remark(line: &str) -> bool {
	SUMMARY.fits(line) || RESULT.fits(line) || HINT.fits(line)
}

pub(crate) fn is_summary_place(line: &str, lead: &str) -> bool {
	RESULT.fits(line) || SUMMARY.fits(lead)
}

pub(crate) fn is_progress(lead: &str, rest: &str) -> bool {
	LOG_LEAD.fits(lead)
		|| !(is_bad(lead) || is_bad(rest))
			&& (FINE.fits(lead) || FINE.fits(rest) || WORK_LEAD.fits(lead))
}

pub(crate) fn place_tone(lead: &str, rest: &str) -> PlaceTone {
	if LOG_LEAD.fits(lead) {
		return PlaceTone::Log;
	}
	if is_bad(lead) || is_bad(rest) || (is_telling(rest) && !GOOD.fits(rest)) {
		return PlaceTone::Telling;
	}
	if GOOD.fits(lead) || GOOD.fits(rest) {
		PlaceTone::Fine
	} else if WORK_LEAD.fits(lead) {
		PlaceTone::Log
	} else {
		PlaceTone::Telling
	}
}

fn holds_bad_word(text: &str) -> bool {
	text.split(|character: char| !(character.is_alphanumeric() || character == '\''))
		.any(is_bad_word)
}

fn is_bad_word(word: &str) -> bool {
	BAD_WORD_LIST
		.iter()
		.any(|bad| word.eq_ignore_ascii_case(bad))
		|| BAD_PART_LIST.iter().any(|part| {
			word.as_bytes()
				.windows(part.len())
				.any(|window| window.eq_ignore_ascii_case(part.as_bytes()))
		})
}
