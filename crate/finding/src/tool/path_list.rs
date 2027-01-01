use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed};

pub(crate) fn line_finding(line: &str) -> Option<Finding> {
	(!line.trim().is_empty()).then(|| Finding {
		path: source_path(line),
		..Finding::error("reported")
	})
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for finding in output.stdout.lines().filter_map(line_finding) {
		report.add(finding);
	}

	report.finish()
}
