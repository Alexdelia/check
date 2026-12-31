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

static CHATTER: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^\W*(?i:(?:found|total|formatted|checked|fixed|ran) )?[0-9]+ (?:[\w-]+ ){0,3}",
		r"(?i:error|warning|problem|issue|file|failure|finding|diagnostic|violation|test|check|info)",
		r"|^error: (?:aborting due to|could not compile|test failed, to rerun|[Rr]ecipe .* failed)",
		r"|\bexit(?:ed with)? (?:code|status)\b",
		r"|^make(?:\[[0-9]+\])?: \*\*\* ",
		r"|^(?:Some errors have detailed explanations|For more information about)",
		r"|^test result: |^test .+ \.\.\. |^failures:$|^-{4} .* -{4}$|^FAILED \(",
		r"|^[=_!]{3,} .* [=_!]{3,}$",
		r"|^\s*=?\s*(?:help|hint|note): ",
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
		r"(?i)^\W*(?:ok|pass(?:ed)?|success(?:ful(?:ly)?)?|unchanged|up to date|no issues.*)\W*$",
		r"|\.{3}\s*(?:ok|passed|done)\W*$|\b100%",
	))
});
static LOG_LEAD: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\W*(?:[0-9][0-9TZ:.,+ -]*\W*)?(?:INFO|DEBUG|TRACE)\b"));
static WORK_LEAD: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"^\W*[A-Za-z][a-z]+ing\b"));

pub(crate) fn is_bad(text: &str) -> bool {
	holds_bad_word(text) && holds_bad_word(&COUNT.replace(text, ""))
}

pub(crate) fn is_chatter(line: &str) -> bool {
	CHATTER.fits(line)
}

pub(crate) fn is_command(line: &str) -> bool {
	COMMAND_START_LIST
		.iter()
		.any(|start| line.starts_with(start))
}

pub(crate) fn is_fine_place(lead: &str, rest: &str) -> bool {
	LOG_LEAD.fits(lead)
		|| !(is_bad(lead) || is_bad(rest))
			&& (FINE.fits(lead) || FINE.fits(rest) || WORK_LEAD.fits(lead) && !is_telling(rest))
}

pub(crate) fn is_progress(lead: &str, rest: &str) -> bool {
	LOG_LEAD.fits(lead)
		|| !(is_bad(lead) || is_bad(rest))
			&& (FINE.fits(lead) || FINE.fits(rest) || WORK_LEAD.fits(lead))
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
