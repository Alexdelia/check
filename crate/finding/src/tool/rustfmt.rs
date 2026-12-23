use std::iter;
use std::sync::LazyLock;

use regex::Captures;

use crate::diagnostic_block::{Margin, block_list};
use crate::matcher::{Matcher, group, number};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed};

const SUMMARY_LIST: &[&str] = &["rustfmt has failed to format", "aborting due to "];

static HUNK: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new("^Diff in (?P<path>.+?)(?::(?P<line>[0-9]+)| at line (?P<at>[0-9]+)):$")
});
static MODULE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new("^Error writing files: (?P<message>.+)$"));

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for text in [output.stdout, output.stderr] {
		for finding in hunk_list(text) {
			report.add(finding);
		}
		read_error(text, &mut report);
		report.text(text);
	}
	report.finish()
}

fn hunk(captures: &Captures<'_>, body: &[&str]) -> Finding {
	let context = body.iter().position(|line| is_change(line));
	let offset = u32::try_from(context.unwrap_or_default()).unwrap_or_default();
	let change = body
		.iter()
		.filter(|line| is_change(line))
		.copied()
		.collect::<Vec<_>>()
		.join("\n");
	Finding {
		line: number(captures, "line")
			.or_else(|| number(captures, "at"))
			.map(|first| first.saturating_add(offset)),
		path: group(captures, "path").and_then(source_path),
		..Finding::error("not formatted").detailed(change)
	}
}

fn hunk_list(text: &str) -> Vec<Finding> {
	let mut finding_list = Vec::new();
	let mut line_list = text.lines().peekable();
	while let Some(line) = line_list.next() {
		if let Some(captures) = HUNK.capture(line) {
			let body: Vec<_> = iter::from_fn(|| {
				line_list.next_if(|next| next.is_empty() || next.starts_with(['+', '-', ' ']))
			})
			.collect();
			finding_list.push(hunk(&captures, &body));
		}
	}
	finding_list
}

fn is_change(line: &str) -> bool {
	line.starts_with(['+', '-'])
}

fn read_error(text: &str, report: &mut Report) {
	for block in block_list(text, Margin::None) {
		let is_summary = SUMMARY_LIST
			.iter()
			.any(|summary| block.message.starts_with(summary));
		if !is_summary {
			report.add(block.finding());
		}
	}
	for line in text.lines() {
		if let Some(captures) = MODULE.capture(line) {
			report.add(Finding::error(
				group(&captures, "message").unwrap_or_default(),
			));
		}
	}
}
