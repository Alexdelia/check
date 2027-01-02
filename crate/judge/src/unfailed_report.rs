use finding::{Finding, is_tap_result};

const DETAIL_LINE_COUNT: usize = 6;

pub(crate) fn unfailed_report(text: &str, code: i32) -> Finding {
	let finding = Finding::error(format!("exit code {code}, but no test failed"));
	let line_list: Vec<&str> = text
		.lines()
		.map(str::trim_end)
		.filter(|line| !line.is_empty() && !is_tap_result(line))
		.collect();
	let start = line_list.len().saturating_sub(DETAIL_LINE_COUNT);
	match line_list.get(start..).unwrap_or_default() {
		[] => finding,
		last_list => finding.detailed(last_list.join("\n")),
	}
}
