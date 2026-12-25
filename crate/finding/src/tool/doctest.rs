use std::sync::LazyLock;

use crate::diagnostic_block::{Margin, block_list};
use crate::matcher::{Matcher, group, number};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::{Output, cargo};
use crate::{Finding, Parsed, Severity};

static FAILURE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^test (?P<path>.+?\.\w+|.+?) - ",
		r"(?P<message>.*\(line (?P<line>[0-9]+)\).* \.\.\. FAILED)$",
	))
});
static SUMMARY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		"^aborting due to |^could not compile |^(?:doc)?test failed, to rerun ",
		"|^[0-9]+ targets? failed",
	))
});

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let text_list = [output.stdout, output.stderr];
	let failure_list: Vec<Finding> = text_list
		.iter()
		.flat_map(|text| text.lines())
		.filter_map(failure)
		.collect();
	if failure_list.is_empty() {
		return cargo::parse(output);
	}
	let mut report = Report::default();
	for found in failure_list {
		report.add(found);
	}
	for text in text_list {
		for block in block_list(text, Margin::None) {
			if block.severity == Severity::Error && SUMMARY.capture(block.message).is_none() {
				report.add(block.finding());
			}
		}
		report.text(text);
	}
	report.finish()
}

fn failure(line: &str) -> Option<Finding> {
	let captures = FAILURE.capture(line)?;
	Some(Finding {
		line: number(&captures, "line"),
		path: group(&captures, "path").and_then(source_path),
		..Finding::error(group(&captures, "message")?)
	})
}
