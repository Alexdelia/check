use std::path::PathBuf;
use std::sync::LazyLock;

use crate::byte_text;
use crate::diagnostic_block::is_snippet;
use crate::matcher::{Matcher, group, number};
use crate::report::Report;
use crate::tool::Output;
use crate::{Finding, Parsed};

const REFUSAL: &str = "Error: ";

static FAILURE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^error when handling (?P<path>.+?): (?P<message>.*?)",
		r"(?: at line (?P<line>[0-9]+), column (?P<column>[0-9]+))?$",
	))
});
static PACKAGE: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"^\S+ -- (?P<path>.+\.toml):$"));

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for text in [output.stdout, output.stderr] {
		read_unused(text, &mut report);
		read_failure(text, &mut report);
		read_refusal(text, &mut report);
		report.text(text);
	}
	report.finish()
}

fn read_failure(text: &str, report: &mut Report) {
	let mut line_list = text.lines();
	while let Some(line) = line_list.next() {
		let Some(captures) = FAILURE.capture(line) else {
			continue;
		};
		let reason = line_list
			.by_ref()
			.find(|next| !next.trim().is_empty() && !is_snippet(next))
			.unwrap_or_default();
		let message = group(&captures, "message").unwrap_or_default();
		report.add(Finding {
			column: number(&captures, "column"),
			line: number(&captures, "line"),
			path: group(&captures, "path").map(byte_text::path),
			..Finding::error(if reason.is_empty() {
				message.to_owned()
			} else {
				format!("{message}: {reason}")
			})
		});
	}
}

fn read_refusal(text: &str, report: &mut Report) {
	if let Some((_, reason)) = format!("\n{text}").split_once(&format!("\n{REFUSAL}")) {
		report.refuse(reason);
	}
}

fn read_unused(text: &str, report: &mut Report) {
	let mut manifest: Option<PathBuf> = None;
	for line in text.lines() {
		match (manifest.as_ref(), line.strip_prefix('\t')) {
			(Some(path), Some(dependency)) => {
				let name = dependency.trim();
				report.add(Finding::error(format!("unused dependency `{name}`")).at(path));
			}
			_ => {
				manifest = PACKAGE
					.capture(line)
					.and_then(|captures| group(&captures, "path").map(byte_text::path));
			}
		}
	}
}
