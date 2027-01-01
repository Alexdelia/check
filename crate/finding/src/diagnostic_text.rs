use std::sync::LazyLock;

use crate::Severity;
use crate::matcher::{Matcher, group};

static BRACKET_SEVERITY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^\[(?P<severity>[A-Za-z]+)\]:? (?P<message>.+?)(?: \((?P<code>[\w./-]+)\))?$")
});
static LEADING_CODE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?P<code>[A-Z]{1,8}[0-9]{3,6}):? (?:\[\*\] )?",
		r"(?:(?P<severity>error|info|note|style|warning): )?(?P<message>.+)$",
	))
});
static LEADING_SEVERITY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?P<severity>[Ff]atal error|[A-Za-z]+)(?:\[(?P<lead>[^\]\s]+)\])?: ",
		r"(?P<message>.+?)(?:\s+\[(?P<code>[A-Za-z-][^\]\s]*)\])?$",
	))
});
static TRAILING_CODE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^(?P<message>.+?)\s+\[(?P<code>[A-Za-z-][^\]\s]*)\]$"));

pub(crate) type SeverityReader = fn(&str) -> Option<Severity>;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DiagnosticText<'text> {
	pub code: Option<&'text str>,
	pub message: &'text str,
	pub severity: Option<Severity>,
	pub word: Option<&'text str>,
}

impl<'text> DiagnosticText<'text> {
	pub(crate) fn read(text: &'text str, severity_of: SeverityReader) -> Self {
		[
			&*BRACKET_SEVERITY,
			&*LEADING_SEVERITY,
			&*LEADING_CODE,
			&*TRAILING_CODE,
		]
		.into_iter()
		.find_map(|matcher| Self::read_with(matcher, text, severity_of))
		.unwrap_or_else(|| Self {
			message: text,
			..Self::default()
		})
	}

	pub(crate) fn read_with(
		matcher: &Matcher,
		text: &'text str,
		severity_of: SeverityReader,
	) -> Option<Self> {
		let captures = matcher.capture(text)?;
		let word = group(&captures, "severity");
		let severity = word.and_then(severity_of);
		if word.is_some() && severity.is_none() {
			return None;
		}
		Some(Self {
			code: group(&captures, "lead").or_else(|| group(&captures, "code")),
			message: group(&captures, "message")?,
			severity,
			word,
		})
	}
}
