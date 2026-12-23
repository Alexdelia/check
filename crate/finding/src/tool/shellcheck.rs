use serde::Deserialize;

use crate::document::position;
use crate::replacement::{self, Replacement};
use crate::source_path::source_path;
use crate::tool::{Output, json};
use crate::{Finding, Parsed, Severity};

#[derive(Debug, Deserialize)]
struct Comment {
	code: u32,
	#[serde(default, deserialize_with = "position")]
	column: Option<u32>,
	file: String,
	fix: Option<Fix>,
	level: String,
	#[serde(default, deserialize_with = "position")]
	line: Option<u32>,
	message: String,
}

#[derive(Debug, Deserialize)]
struct Document {
	comments: Vec<Comment>,
}

#[derive(Debug, Deserialize)]
struct Fix {
	replacements: Vec<Change>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Change {
	column: u32,
	end_column: u32,
	end_line: u32,
	line: u32,
	replacement: String,
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	json::parse(output, |report, document: Document| {
		for comment in &document.comments {
			report.describe(finding(comment));
		}
	})
}

fn finding(comment: &Comment) -> Finding {
	let code = comment.code;
	let finding = Finding {
		code: Some(format!("SC{code}")),
		column: comment.column,
		line: comment.line,
		path: source_path(&comment.file),
		severity: Severity::from_word(&comment.level).unwrap_or_default(),
		..Finding::error(&comment.message)
	};
	let replacement_list: Vec<_> = comment
		.fix
		.iter()
		.flat_map(|fix| &fix.replacements)
		.map(|change| Replacement {
			end: (change.end_line, change.end_column),
			path: None,
			start: (change.line, change.column),
			text: &change.replacement,
		})
		.collect();
	let detail = replacement::describe("", &replacement_list, &finding);
	finding.detailed(detail)
}
