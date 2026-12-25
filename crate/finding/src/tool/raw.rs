use crate::Parsed;
use crate::report::Report;
use crate::tool::Output;

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	report.text(output.stdout);
	report.text(output.stderr);
	report.finish()
}
