use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed};

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for line in output.stdout.lines().filter(|line| !line.trim().is_empty()) {
		report.add(Finding {
			path: source_path(line),
			..Finding::error("reported")
		});
	}
	report.text(output.stdout);
	report.text(output.stderr);
	report.finish()
}
