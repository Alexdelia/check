use std::sync::LazyLock;

use crate::diagnostic_block::{Block, Margin, block_list};
use crate::diagnostic_text::DiagnosticText;
use crate::matcher::{Matcher, group, number};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed, Severity};

const NOTE: &str = "note";

static EXTENSION: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"\.[A-Za-z][\w-]*$"));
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
	}
	report.finish()
}

fn is_sentence(path: &str) -> bool {
	let is_path_like = path.contains('/') || EXTENSION.capture(path).is_some();
	path.contains(' ') && (!is_path_like || path.contains(": ") || path.contains(" /"))
}

pub(crate) fn line_finding(line: &str) -> Option<Finding> {
	read_line(line).map(|(finding, _)| finding)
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
	let rest = DiagnosticText::read(group(&captures, "rest")?, Severity::from_word);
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
		severity: rest.severity.unwrap_or_default(),
		..Finding::error(rest.message)
	};
	let is_note = rest.word == Some(NOTE) && rest.code.is_none();
	Some((finding, is_note))
}
