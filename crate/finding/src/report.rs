use std::collections::HashSet;
use std::sync::LazyLock;

use crate::byte_text;
use crate::matcher::Matcher;
use crate::plain_text::plain;
use crate::{Finding, Parsed, Severity};

const DETAIL_LIMIT: usize = 6;
const NO_MESSAGE: &str = "reported";
const UNREADABLE: &str = "its JSON report is not readable";

static JSON_START: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r#"^\s*(?:\{|\[\s*(?:[{"\[]|$))"#));

#[derive(Default)]
pub(crate) struct Report {
	finding_list: Vec<Finding>,
	line_list: Vec<String>,
	refusal: Option<String>,
	seen_set: HashSet<Finding>,
}

impl Report {
	pub(crate) fn add(&mut self, finding: Finding) {
		let whole = normal(finding);
		if self.seen_set.insert(whole.clone()) {
			self.finding_list.push(whole);
		}
	}

	pub(crate) fn block(&mut self, text: &str) {
		self.text(&plain(text));
		self.line("");
	}

	pub(crate) fn describe(&mut self, finding: Finding) {
		self.describe_with(finding, "");
	}

	pub(crate) fn describe_inactive(&mut self, finding: Finding, reason: &str) {
		let text = described(&normal(finding));
		self.text(&format!("{reason}: {text}"));
	}

	pub(crate) fn describe_with(&mut self, finding: Finding, more: &str) {
		let whole = normal(finding);
		if !self.seen_set.contains(&whole) {
			self.text(&described(&whole));
			self.text(&indented(&written_line_list(more)));
		}
		self.add(whole);
	}

	pub(crate) fn finish(self) -> Parsed {
		Parsed {
			error_line: None,
			finding_list: self
				.finding_list
				.into_iter()
				.map(|finding| Finding {
					detail: finding.detail.as_deref().map(shortened),
					..finding
				})
				.collect(),
			refusal: self.refusal,
			skipped: None,
			text: self.line_list.join("\n").trim_end().to_owned(),
		}
	}

	pub(crate) fn line(&mut self, line: &str) {
		self.line_list.push(clean(line));
	}

	pub(crate) fn refuse(&mut self, reason: &str) {
		if self.refusal.is_none() {
			self.refusal = Some(normal_message(reason));
		}
	}

	pub(crate) fn refuse_broken(&mut self, line: &str) {
		if JSON_START.capture(line).is_some() {
			self.refuse(UNREADABLE);
		}
	}

	pub(crate) fn refuse_unread(&mut self) {
		self.refuse(UNREADABLE);
	}

	pub(crate) fn report_line(&mut self, line: &str) {
		self.refuse_broken(line);
		self.line(line);
	}

	pub(crate) fn text(&mut self, text: &str) {
		if !text.is_empty() {
			self.line_list.push(clean(text));
		}
	}
}

pub(crate) fn one_line(text: &str) -> String {
	plain(text)
		.lines()
		.map(str::trim)
		.filter(|line| !line.is_empty())
		.collect::<Vec<_>>()
		.join(" ")
}

fn clean(text: &str) -> String {
	let has_control = text
		.contains(|character: char| character.is_control() && !matches!(character, '\n' | '\t'));
	if has_control {
		byte_text::readable(&plain(text))
	} else {
		byte_text::readable(text)
	}
}

fn described(finding: &Finding) -> String {
	let place = described_place(finding);
	let severity = match finding.severity {
		Severity::Error => "",
		Severity::Info => "info: ",
		Severity::Warning => "warning: ",
	};
	let separator = if place.is_empty() { "" } else { ": " };
	let message = &finding.message;
	let code = finding
		.code
		.as_ref()
		.map_or_else(String::new, |code| format!(" [{code}]"));
	let head = format!("{place}{separator}{severity}{message}{code}");
	[
		head,
		indented(finding.detail.as_deref().unwrap_or_default()),
	]
	.into_iter()
	.filter(|part| !part.is_empty())
	.collect::<Vec<_>>()
	.join("\n")
}

fn described_place(finding: &Finding) -> String {
	match (&finding.path, finding.line, finding.column) {
		(None, Some(line), Some(column)) => format!("line {line}:{column}"),
		(None, Some(line), None) => format!("line {line}"),
		_ => finding.place(),
	}
}

fn indented(text: &str) -> String {
	text.lines()
		.map(|line| format!("\t{line}"))
		.collect::<Vec<_>>()
		.join("\n")
}

fn normal(finding: Finding) -> Finding {
	let detail = finding
		.detail
		.map(|detail| written_line_list(&detail))
		.filter(|detail| !detail.is_empty());
	Finding {
		code: finding
			.code
			.map(|code| byte_text::readable(&one_line(&code)))
			.filter(|code| !code.is_empty()),
		detail,
		message: normal_message(&finding.message),
		..finding
	}
}

fn normal_message(message: &str) -> String {
	let line = byte_text::readable(&one_line(message));
	let sentence = match line.strip_suffix('.') {
		Some(sentence) if !sentence.ends_with('.') => sentence,
		_ => &line,
	};
	if sentence.is_empty() {
		NO_MESSAGE.to_owned()
	} else {
		sentence.to_owned()
	}
}

fn shortened(detail: &str) -> String {
	if detail.lines().count() <= DETAIL_LIMIT {
		return detail.to_owned();
	}
	detail
		.lines()
		.take(DETAIL_LIMIT.saturating_sub(1))
		.chain(["..."])
		.collect::<Vec<_>>()
		.join("\n")
}

fn written_line_list(text: &str) -> String {
	byte_text::readable(&plain(text))
		.lines()
		.map(str::trim_end)
		.filter(|line| !line.is_empty())
		.collect::<Vec<_>>()
		.join("\n")
}
