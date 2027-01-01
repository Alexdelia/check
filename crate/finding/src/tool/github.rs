use std::sync::LazyLock;

use crate::matcher::{Matcher, group};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed, Severity};

const COMMAND: &str = "::";
const COMMAND_LIST: &[(&str, Severity)] = &[
	("error", Severity::Error),
	("warning", Severity::Warning),
	("notice", Severity::Info),
];
const ESCAPE_LIST: &[(&str, &str)] = &[
	("%0A", "\n"),
	("%0D", ""),
	("%2C", ","),
	("%3A", ":"),
	("%25", "%"),
];

static CODE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^(?:\S+ \()?(?P<code>[\w./:@-]+)\)?$"));
static OWN_PLACE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^[^\s:]+:(?P<line>[0-9]+)(?::[0-9]+)?: (?P<message>.+)$"));

pub(crate) struct Annotation<'text> {
	message: &'text str,
	option: &'text str,
	severity: Severity,
}

impl<'text> Annotation<'text> {
	pub(crate) fn finding(&self) -> Finding {
		let position = |name| {
			option_value(self.option, name)?
				.parse()
				.ok()
				.filter(|at| *at > 0)
		};
		let line: Option<u32> = position("line");
		let written = unescaped(self.message);
		let (message, detail) = written.split_once('\n').unwrap_or((&written, ""));
		let title = option_value(self.option, "title").map(unescaped);
		let code = title.as_deref().and_then(title_code);
		let told = without_code(without_place(message, line), code);
		let whole = title
			.as_deref()
			.filter(|text| code.is_none() && !text.is_empty())
			.map_or_else(|| told.to_owned(), |text| format!("{text}: {told}"));
		Finding {
			code: code.map(ToOwned::to_owned),
			column: position("col"),
			line,
			path: option_value(self.option, "file").and_then(|file| source_path(&unescaped(file))),
			severity: self.severity,
			..Finding::error(whole)
		}
		.detailed(detail)
	}

	pub(crate) fn read(line: &'text str) -> Option<Self> {
		let command = line.trim_start().strip_prefix(COMMAND)?;
		let (after, severity) = COMMAND_LIST
			.iter()
			.find_map(|(word, severity)| Some((command.strip_prefix(word)?, *severity)))?;
		let (option, message) = after.split_once(COMMAND)?;
		(option.is_empty() || option.starts_with(' ')).then_some(Self {
			message,
			option: option.trim_start(),
			severity,
		})
	}

	pub(crate) const fn severity(&self) -> Severity {
		self.severity
	}
}

pub(crate) fn annotation_iter(output: Output<'_>) -> impl Iterator<Item = Annotation<'_>> {
	[output.stdout, output.stderr]
		.into_iter()
		.flat_map(str::lines)
		.filter_map(Annotation::read)
}

pub(crate) fn line_finding(line: &str) -> Option<Finding> {
	Annotation::read(line).map(|annotation| annotation.finding())
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for annotation in annotation_iter(output) {
		report.add(annotation.finding());
	}
	report.finish()
}

fn option_value<'text>(option: &'text str, name: &str) -> Option<&'text str> {
	option
		.split(',')
		.filter_map(|pair| pair.split_once('='))
		.find(|(key, _)| key.trim() == name)
		.map(|(_, value)| value)
}

fn title_code(title: &str) -> Option<&str> {
	let captures = CODE.capture(title)?;
	group(&captures, "code")
}

fn unescaped(text: &str) -> String {
	ESCAPE_LIST
		.iter()
		.fold(text.to_owned(), |known, (escape, character)| {
			known.replace(escape, character)
		})
}

fn without_code<'text>(message: &'text str, code: Option<&str>) -> &'text str {
	code.and_then(|known| message.strip_prefix(known))
		.and_then(|rest| rest.strip_prefix([' ', ':']))
		.map_or(message, str::trim_start)
}

fn without_place(message: &str, line: Option<u32>) -> &str {
	let own = || {
		let captures = OWN_PLACE.capture(message)?;
		let is_same = group(&captures, "line")?.parse().ok() == line;
		group(&captures, "message").filter(|_| is_same)
	};
	own().unwrap_or(message)
}
