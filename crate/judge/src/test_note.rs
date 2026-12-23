use rust::TestReport;

pub(crate) fn test_note(report: &TestReport) -> Option<String> {
	let test_count = report.test_failed.saturating_add(report.test_passed);
	let test = (test_count > 0).then(|| match test_count {
		1 => "1 test".to_owned(),
		_ => format!("{test_count} tests"),
	});
	let binary = (report.binary_total > 0).then(|| {
		format!(
			"{run} of {total} binaries run",
			run = report.binary_run,
			total = report.binary_total
		)
	});
	let line = report
		.coverage
		.map(|coverage| format!("lines {percent}", percent = coverage.line.percent()));
	let part_list: Vec<String> = [test, binary, line, ignored_input(report)]
		.into_iter()
		.flatten()
		.collect();
	(!part_list.is_empty()).then(|| part_list.join(", "))
}

fn ignored_input(report: &TestReport) -> Option<String> {
	let path_list: Vec<String> = report
		.ignored_input_list
		.iter()
		.map(|path| path.display().to_string())
		.collect();
	(!path_list.is_empty()).then(|| {
		format!(
			"not stored: reads {list}, ignored by git",
			list = path_list.join(" ")
		)
	})
}
