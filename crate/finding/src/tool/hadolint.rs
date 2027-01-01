use std::sync::LazyLock;

use regex::Captures;

use crate::document::{Piece, piece_list};
use crate::matcher::{Matcher, group, number};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::tool::sarif::{self, Address};
use crate::tool::sarif_document::Sarif;
use crate::{Finding, Parsed, Severity};

const CONFIG_ERROR: &str = "Error parsing your config file";
const ESCAPED_LINE_END: &str = r"\n";

static CONFIG_PATH: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^[^']*'(?P<path>.+?)':(?:\\n|$)"));
static CRASH: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"(?m)^hadolint: (?P<kind>Uncaught exception).*(?:\n+(?P<reason>\S.*))?")
});
static LINE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?P<path>.+?):(?P<line>[0-9]+)(?:",
		r" (?P<code>[A-Z]+[0-9]+) (?P<severity>error|info|style|warning): (?P<rule>.+)",
		r"|:(?P<column>[0-9]+) (?P<syntax>.+))$",
	))
});

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for piece in piece_list::<Sarif>(output.stdout) {
		match piece {
			Piece::Document(document) => sarif::read(&document, Address::RawPath, &mut report),
			Piece::Line(line) => {
				if let Some(captures) = LINE.capture(line) {
					report.add(line_finding(&captures));
				}
				report.report_line(line);
			}
			Piece::Unread => report.refuse_unread(),
		}
	}
	for text in [output.stdout, output.stderr] {
		if let Some(broken) = broken_configuration(text) {
			report.add(broken);
		}
		if let Some(captures) = CRASH.capture(text) {
			let reason = group(&captures, "reason").or_else(|| group(&captures, "kind"));
			report.refuse(reason.unwrap_or_default());
		}
	}
	report.text(output.stderr);
	report.finish()
}

fn broken_configuration(text: &str) -> Option<Finding> {
	let whole = text.trim_end().lines().collect::<Vec<_>>();
	let start = whole
		.iter()
		.position(|line| line.trim_start_matches('"').starts_with(CONFIG_ERROR))?;
	let first = whole.get(start)?;
	let message = if first.contains(ESCAPED_LINE_END) {
		(*first).to_owned()
	} else {
		whole.get(start..)?.join(ESCAPED_LINE_END)
	};
	let reason = last_paragraph(message.trim_matches('"'));
	let path = CONFIG_PATH.capture(message.trim_matches('"'));
	Some(Finding {
		path: path.and_then(|captures| group(&captures, "path").and_then(source_path)),
		..Finding::error(reason)
	})
}

fn last_paragraph(message: &str) -> &str {
	let mut rest = message;
	while let Some(shorter) = rest.strip_suffix(ESCAPED_LINE_END) {
		rest = shorter;
	}
	rest.rsplit(r"\n\n").next().unwrap_or(rest)
}

fn line_finding(captures: &Captures<'_>) -> Finding {
	let message = group(captures, "rule").or_else(|| group(captures, "syntax"));
	Finding {
		code: group(captures, "code").map(ToOwned::to_owned),
		column: number(captures, "column"),
		line: number(captures, "line"),
		path: group(captures, "path").and_then(source_path),
		severity: group(captures, "severity")
			.and_then(Severity::from_word)
			.unwrap_or_default(),
		..Finding::error(message.unwrap_or_default())
	}
}
