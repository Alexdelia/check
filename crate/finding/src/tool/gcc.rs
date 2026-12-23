use std::sync::LazyLock;

use crate::diagnostic_block::{Block, Margin, block_list};
use crate::matcher::{Matcher, group, number};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed, Severity};

const NOTE: &str = "note";

static BRACKET_SEVERITY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^\[(?P<severity>[A-Za-z]+)\]:? (?P<message>.+?)(?: \((?P<code>[\w./-]+)\))?$")
});
static EXTENSION: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"\.[A-Za-z][\w-]*$"));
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
static PLACE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?P<path>[^\s:](?:[^:]|:[^0-9])*?):(?P<line>[0-9]+)(?:[:.](?P<column>[0-9]+))?",
		r"(?:-[0-9.:]*[0-9])?(?P<mark>:?)\s*(?P<rest>\S.*)$",
	))
});
static PROGRAM: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^[a-z][a-z-]*:(?P<path>[^:\s][^:]*)$"));
static TIME: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new("^[0-9]+$|^[0-9]{4}-[0-9]{2}-[0-9]{2}[T ][0-9]{2}$"));
static TRAILING_CODE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^(?P<message>.+?)\s+\[(?P<code>[A-Za-z-][^\]\s]*)\]$"));

#[derive(Default)]
struct Rest<'text> {
	code: Option<&'text str>,
	message: &'text str,
	severity: Option<&'text str>,
}

impl<'text> Rest<'text> {
	fn is_note(&self) -> bool {
		self.severity == Some(NOTE) && self.code.is_none()
	}

	fn read(text: &'text str) -> Self {
		[
			&*BRACKET_SEVERITY,
			&*LEADING_SEVERITY,
			&*LEADING_CODE,
			&*TRAILING_CODE,
		]
		.into_iter()
		.find_map(|matcher| Self::read_with(matcher, text))
		.unwrap_or_else(|| Self {
			message: text,
			..Self::default()
		})
	}

	fn read_with(matcher: &Matcher, text: &'text str) -> Option<Self> {
		let captures = matcher.capture(text)?;
		let severity = group(&captures, "severity");
		if severity.is_some_and(|word| Severity::from_word(word).is_none()) {
			return None;
		}
		Some(Self {
			code: group(&captures, "lead").or_else(|| group(&captures, "code")),
			message: group(&captures, "message")?,
			severity,
		})
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for text in [output.stdout, output.stderr] {
		for finding in line_finding_list(text) {
			report.add(finding);
		}
		for block in block_list(text, Margin::Indented) {
			if block.is_located() {
				report.add(Block::finding(&block));
			}
		}
		report.text(text);
	}
	report.finish()
}

fn is_sentence(path: &str) -> bool {
	let is_path_like = path.contains('/') || EXTENSION.capture(path).is_some();
	path.contains(' ') && (!is_path_like || path.contains(": ") || path.contains(" /"))
}

fn line_finding_list(text: &str) -> Vec<Finding> {
	let mut finding_list: Vec<Finding> = Vec::new();
	for (finding, is_note) in text.lines().filter_map(read_line) {
		match finding_list.last_mut() {
			Some(previous) if is_note => {
				let place = finding.place();
				let message = finding.message;
				let known = previous.detail.take().unwrap_or_default();
				previous.detail = Some(format!("{known}{place}: {message}\n"));
			}
			_ => finding_list.push(finding),
		}
	}
	finding_list
}

fn read_line(line: &str) -> Option<(Finding, bool)> {
	let captures = PLACE.capture(line)?;
	let whole_path = group(&captures, "path")?;
	let column = number(&captures, "column");
	let rest = Rest::read(group(&captures, "rest")?);
	let has_mark = group(&captures, "mark").is_some();
	let is_text = column.is_none() && is_sentence(whole_path);
	let is_plain = rest.severity.is_none() && rest.code.is_none();
	let is_foreign = whole_path.contains("://") || TIME.capture(whole_path).is_some();
	if is_foreign || (is_plain && (is_text || !has_mark)) {
		return None;
	}
	let path = PROGRAM
		.capture(whole_path)
		.and_then(|program| group(&program, "path"))
		.unwrap_or(whole_path);
	let finding = Finding {
		code: rest.code.map(ToOwned::to_owned),
		column,
		line: number(&captures, "line"),
		path: source_path(path),
		severity: rest
			.severity
			.and_then(Severity::from_word)
			.unwrap_or_default(),
		..Finding::error(rest.message)
	};
	Some((finding, rest.is_note()))
}
