use rust::TestReport;

pub(crate) fn test_note(report: &TestReport) -> Option<String> {
	let part_list: Vec<String> = [
		test(report),
		(report.test_skipped > 0).then(|| format!("{count} ignored", count = report.test_skipped)),
		binary(report),
		report
			.coverage
			.map(|coverage| format!("lines {percent}", percent = coverage.line.percent())),
		unkeyed_input(report),
	]
	.into_iter()
	.flatten()
	.collect();
	(!part_list.is_empty()).then(|| part_list.join(", "))
}

fn binary(report: &TestReport) -> Option<String> {
	(report.binary_total > 0).then(|| {
		format!(
			"{run} of {total} binaries run",
			run = report.binary_run,
			total = report.binary_total
		)
	})
}

fn unkeyed_input(report: &TestReport) -> Option<String> {
	let path_list: Vec<String> = report
		.unkeyed_input_list
		.iter()
		.map(|path| path.display().to_string())
		.collect();
	(!path_list.is_empty()).then(|| {
		format!(
			"not stored: reads {list}, no input of the check",
			list = path_list.join(" ")
		)
	})
}

fn test(report: &TestReport) -> Option<String> {
	let is_empty_pass = report.passed && report.binary_total == 0;
	match report.test_failed.saturating_add(report.test_passed) {
		0 => (is_empty_pass || report.binary_run > 0).then(|| "0 tests".to_owned()),
		1 => Some("1 test".to_owned()),
		count => Some(format!("{count} tests")),
	}
}
