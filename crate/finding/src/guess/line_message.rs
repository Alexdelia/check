use std::ops::RangeInclusive;
use std::sync::LazyLock;

use crate::Severity;
use crate::diagnostic_text::DiagnosticText;
use crate::matcher::Matcher;

const ASCII_EDGE_LIST: &[char] = &[' ', '\t', ':', '|', ',', '-', '>', '=', '*', '~', '^', ';'];
const QUOTE_RANGE: RangeInclusive<char> = '\u{2018}'..='\u{201F}';
const CONNECTOR_LIST: &[&str] = &["at", "from", "in", "main"];

static FORM_LIST: LazyLock<[Matcher; 8]> = LazyLock::new(|| {
	[
		Matcher::new(concat!(
			r"^(?P<severity>[A-Za-z]+)\s+(?P<code>[A-Z]{1,8}[0-9]{1,6}(?:/[\w./-]+)?):?",
			r"\s+(?P<message>.+)$",
		)),
		Matcher::new(r"^(?P<code>[A-Z]{1,8}[0-9]{2,6}) \((?P<severity>[a-z]+)\): (?P<message>.+)$"),
		Matcher::new(concat!(
			r"^(?P<severity>[A-Za-z]+)\s{2,}(?P<message>.+?)",
			r"\s{2,}(?P<code>[@a-z][\w@/.-]*)$",
		)),
		Matcher::new(concat!(
			r"^(?P<severity>[A-Za-z]+)(?:\s{2,}|\s*[\x{2022}-]\s+)(?P<message>.+?)",
			r"(?:\s+\((?P<code>[a-z][\w./-]*)\))?$",
		)),
		Matcher::new(r"^\[(?P<code>[A-Z]+[0-9]+[^\]\s]*)\]:? (?P<message>.+)$"),
		Matcher::new(
			r"^(?P<code>[A-Z]{1,8}[0-9]{2,6}): (?P<message>.+?)(?: \([a-z]+(?:-[a-z]+)*\))?$",
		),
		Matcher::new(r"^\((?P<severity>[A-Z]+)/[0-9]\) (?P<message>.+)$"),
		Matcher::new(r"^(?P<message>.+?)\s+\((?P<code>[a-z]+(?:-[a-z]+)+)\)$"),
	]
});

pub(crate) fn is_telling(text: &str) -> bool {
	let mut word_iter = text.split_whitespace().filter(|word| has_letter(word));
	match (word_iter.next(), word_iter.next(), word_iter.next()) {
		(None, _, _) | (Some(_), None, _) => false,
		(Some(first), Some(_), None) => !CONNECTOR_LIST.contains(&first),
		(Some(_), Some(_), Some(_)) => true,
	}
}

pub(crate) fn trimmed(text: &str) -> &str {
	let whole = text.trim_start_matches(is_edge);
	let inner = whole.trim_end_matches(is_edge);
	let is_open = inner.rfind('<') > inner.rfind('>');
	if is_open
		&& whole
			.get(inner.len()..)
			.is_some_and(|rest| rest.starts_with('>'))
	{
		whole.get(..inner.len().saturating_add(1)).unwrap_or(inner)
	} else {
		inner
	}
}

pub(crate) fn diagnostic(text: &str) -> DiagnosticText<'_> {
	let severity_of = Severity::from_long_word;
	FORM_LIST
		.iter()
		.find_map(|form| DiagnosticText::read_with(form, text, severity_of))
		.unwrap_or_else(|| DiagnosticText::read(text, severity_of))
}

pub(crate) fn has_letter(text: &str) -> bool {
	text.contains(char::is_alphabetic)
}

fn is_edge(character: char) -> bool {
	if character.is_ascii() {
		ASCII_EDGE_LIST.contains(&character)
	} else {
		!character.is_alphanumeric() && !QUOTE_RANGE.contains(&character)
	}
}
