use regex::{Captures, Regex};

use crate::matcher::{group, number};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::{Finding, Parsed, Severity};

const GROUP_LIST: &[&str] = &["path", "line", "column", "severity", "code", "message"];

pub(crate) fn error(pattern: &str) -> Option<String> {
	let regex = match Regex::new(pattern) {
		Ok(regex) => regex,
		Err(failure) => return Some(reason(&failure)),
	};
	let name_list: Vec<_> = regex.capture_names().flatten().collect();
	if let Some(name) = name_list.iter().find(|name| !GROUP_LIST.contains(name)) {
		let known = GROUP_LIST.join(", ");
		return Some(format!("unknown group `{name}`, known: {known}"));
	}
	(!name_list.contains(&"message") && !name_list.contains(&"path"))
		.then(|| "needs a named group `message` or `path`".to_owned())
}

pub(crate) fn line_finding(regex: &Regex, line: &str) -> Option<Finding> {
	finding(&regex.captures(line)?)
}

pub(crate) fn parse(pattern: &str, output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	if let Ok(regex) = Regex::new(pattern) {
		output
			.stdout
			.lines()
			.chain(output.stderr.lines())
			.filter_map(|line| line_finding(&regex, line))
			.for_each(|finding| report.add(finding));
	}

	report.finish()
}

fn finding(captures: &Captures<'_>) -> Option<Finding> {
	let message = group(captures, "message");
	let path = group(captures, "path");
	if message.is_none() && path.is_none() {
		return None;
	}
	Some(Finding {
		code: group(captures, "code").map(ToOwned::to_owned),
		column: number(captures, "column"),
		line: number(captures, "line"),
		path: path.and_then(source_path),
		severity: group(captures, "severity")
			.and_then(Severity::from_word)
			.unwrap_or_default(),
		..Finding::error(message.unwrap_or_default())
	})
}

fn reason(failure: &regex::Error) -> String {
	let text = failure.to_string();
	let last = text.lines().last().unwrap_or_default().trim();
	last.strip_prefix("error: ").unwrap_or(last).to_owned()
}
