use std::iter;
use std::sync::LazyLock;

use regex::Captures;
use serde::Deserialize;

use crate::diagnostic_block::is_snippet;
use crate::document::{Piece, piece_list};
use crate::matcher::{Matcher, group, number};
use crate::replacement::{self, Replacement};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed, Severity};

const CONFIG_ERROR: &str = "config error: ";
const CUT_REPORT: &str = "the report of statix is not readable";
const NO_REPORT: &str = "[]";

static LINE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?P<path>.+)>(?P<line>[0-9]+):(?P<column>[0-9]+):(?P<severity>[A-Z]):[0-9]+:",
		r"(?:\[(?P<code>\w+)\] )?(?P<message>.+)$",
	))
});

static MISSING: LazyLock<Matcher> = LazyLock::new(|| Matcher::new("file not found: (?P<path>.+)$"));
static UNREADABLE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new("^`(?P<path>.+)` (?P<message>contains non-utf8 content)$"));

#[derive(Debug, Deserialize)]
struct Diagnostic {
	at: Range,
	message: String,
	suggestion: Option<Suggestion>,
}

#[derive(Debug, Deserialize)]
struct File {
	file: String,
	report: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
struct Place {
	column: u32,
	line: u32,
}

#[derive(Debug, Deserialize)]
struct Range {
	from: Place,
	to: Place,
}

#[derive(Debug, Deserialize)]
struct Rule {
	diagnostics: Vec<Diagnostic>,
	name: Option<String>,
	severity: String,
}

#[derive(Debug, Deserialize)]
struct Suggestion {
	at: Range,
	fix: String,
}

impl Place {
	const fn pair(&self) -> (u32, u32) {
		(self.line, self.column)
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	let mut line_list = Vec::new();
	for piece in piece_list(output.stdout) {
		match piece {
			Piece::Document(file) => read_file(&file, &mut report),
			Piece::Line(line) => {
				line_list.push(line);
				read_line(line, &mut report);
			}
			Piece::Unread => report.refuse_unread(),
		}
	}
	read_failure(line_list.into_iter(), &mut report);
	read_failure(output.stderr.lines(), &mut report);
	report.text(output.stderr);
	report.finish()
}

fn broken_configuration<'text>(
	line: &'text str,
	rest: &mut impl Iterator<Item = &'text str>,
) -> Option<Finding> {
	if !line.starts_with(CONFIG_ERROR) {
		return None;
	}
	let reason = rest
		.take_while(|next| !next.trim().is_empty())
		.filter(|next| !is_snippet(next));
	let message = iter::once(line)
		.chain(reason)
		.collect::<Vec<_>>()
		.join(": ");
	let missing = MISSING.capture(line);
	Some(Finding {
		path: missing.and_then(|captures| group(&captures, "path").and_then(source_path)),
		..Finding::error(message)
	})
}

fn finding(file: &File, rule: &Rule, diagnostic: &Diagnostic) -> Finding {
	let finding = Finding {
		code: rule.name.clone(),
		column: Some(diagnostic.at.from.column),
		is_repairable: diagnostic.suggestion.is_some(),
		line: Some(diagnostic.at.from.line),
		path: source_path(&file.file),
		severity: Severity::from_word(&rule.severity).unwrap_or_default(),
		..Finding::error(&diagnostic.message)
	};
	let replacement_list: Vec<_> = diagnostic
		.suggestion
		.iter()
		.map(|suggestion| Replacement {
			end: suggestion.at.to.pair(),
			path: None,
			start: suggestion.at.from.pair(),
			text: &suggestion.fix,
		})
		.collect();
	let detail = replacement::describe("", &replacement_list, &finding);
	finding.detailed(detail)
}

fn is_report(line: &str) -> bool {
	["", NO_REPORT].contains(&line.trim()) || LINE.capture(line).is_some()
}

fn line_finding(captures: &Captures<'_>) -> Finding {
	Finding {
		code: group(captures, "code").map(ToOwned::to_owned),
		column: number(captures, "column"),
		line: number(captures, "line"),
		path: group(captures, "path").and_then(source_path),
		severity: group(captures, "severity")
			.and_then(Severity::from_word)
			.unwrap_or_default(),
		..Finding::error(group(captures, "message").unwrap_or_default())
	}
}

fn read_failure<'text>(mut line_list: impl Iterator<Item = &'text str>, report: &mut Report) {
	let mut unknown_list = Vec::new();
	while let Some(line) = line_list.next() {
		if is_report(line) {
			continue;
		}
		match unreadable(line).or_else(|| broken_configuration(line, &mut line_list)) {
			Some(found) => report.add(found),
			None => unknown_list.push(line),
		}
	}
	if let Some((first, rest)) = unknown_list.split_first() {
		let found = if first.starts_with(['{', '[']) {
			Finding::error(CUT_REPORT)
		} else {
			Finding::error(*first)
		};
		report.add(found.detailed(rest.join("\n")));
	}
}

fn read_file(file: &File, report: &mut Report) {
	for rule in &file.report {
		for diagnostic in &rule.diagnostics {
			report.describe(finding(file, rule, diagnostic));
		}
	}
}

fn read_line(line: &str, report: &mut Report) {
	match LINE.capture(line) {
		Some(captures) => report.describe(line_finding(&captures)),
		None => report.line(line),
	}
}

fn unreadable(line: &str) -> Option<Finding> {
	let captures = UNREADABLE.capture(line)?;
	Some(Finding {
		path: group(&captures, "path").and_then(source_path),
		..Finding::error(group(&captures, "message")?)
	})
}
