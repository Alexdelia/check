use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::document::{Piece, piece_list, position};
use crate::matcher::Matcher;
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::tool::redaction::{Redaction, is_field};
use crate::{Finding, Parsed};

const HIDDEN: &str = "report not readable, hidden because it may hold secrets";

static LOG: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new("^[0-9]{1,2}:[0-9]{2}[AP]M (?:DBG|ERR|FTL|INF|PNC|TRC|WRN) "));

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Leak {
	commit: Option<String>,
	description: String,
	file: String,
	#[serde(default)]
	r#match: String,
	#[serde(rename = "RuleID")]
	rule: String,
	#[serde(default)]
	secret: String,
	#[serde(default, deserialize_with = "position")]
	start_column: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	start_line: Option<u32>,
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut leak_list = Vec::new();
	let mut line_list = Vec::new();
	for piece in piece_list::<Vec<Leak>>(output.stdout) {
		match piece {
			Piece::Document(found) => leak_list.extend(found),
			Piece::Line(line) => line_list.push(line),
		}
	}
	let mut redaction = Redaction::default();
	for leak in &leak_list {
		redaction.add(&leak.r#match);
		redaction.add(&leak.secret);
	}
	let mut report = Report::default();
	report.text(&other_text(&line_list, &redaction));
	let mut description_map = HashMap::new();
	for leak in &leak_list {
		let description = description_map
			.entry(leak.description.as_str())
			.or_insert_with(|| redaction.apply(&leak.description));
		report.describe(finding(leak, description));
	}
	report.text(&redaction.apply(output.stderr));
	report.finish()
}

fn finding(leak: &Leak, description: &str) -> Finding {
	let commit = leak
		.commit
		.as_deref()
		.filter(|commit| !commit.is_empty())
		.map(|commit| format!("commit {commit}"));
	Finding {
		code: Some(leak.rule.clone()),
		column: leak.start_column,
		detail: commit,
		line: leak.start_line,
		path: source_path(&leak.file),
		..Finding::error(description)
	}
}

fn is_known(line: &str) -> bool {
	line.trim().is_empty() || is_field(line) || LOG.capture(line).is_some()
}

fn other_text(line_list: &[&str], redaction: &Redaction) -> String {
	let text = redaction.apply(&line_list.join("\n"));
	if text.lines().all(is_known) {
		text
	} else {
		HIDDEN.to_owned()
	}
}
