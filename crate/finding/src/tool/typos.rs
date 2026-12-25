use serde::Deserialize;

use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::{Output, json};
use crate::{Finding, Parsed};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
enum Message {
	BinaryFile {
		path: String,
	},
	Error {
		line_num: Option<u32>,
		msg: String,
		path: Option<String>,
	},
	Typo {
		byte_offset: u32,
		corrections: Option<Vec<String>>,
		line_num: Option<u32>,
		path: Option<String>,
		typo: String,
	},
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	json::parse(output, read)
}

fn read(report: &mut Report, message: Message) {
	match message {
		Message::BinaryFile { path } => report.line(&format!("{path}: binary file, skipped")),
		Message::Error {
			line_num,
			msg,
			path,
		} => report.describe(Finding {
			line: line_num,
			path: path.as_deref().and_then(source_path),
			..Finding::error(msg)
		}),
		Message::Typo {
			byte_offset,
			corrections,
			line_num,
			path,
			typo,
		} => {
			let correction_list = corrections.unwrap_or_default();
			let correction = correction(&typo, &correction_list);
			report.describe(Finding {
				column: line_num.map(|_| byte_offset.saturating_add(1)),
				is_repairable: correction_list.len() == 1,
				line: line_num,
				path: path.as_deref().and_then(source_path),
				..Finding::error(if line_num.is_some() {
					correction
				} else {
					format!("file name: {correction}")
				})
			});
		}
	}
}

fn correction(typo: &str, correction_list: &[String]) -> String {
	if correction_list.is_empty() {
		return format!("`{typo}` is disallowed");
	}
	let correction = correction_list
		.iter()
		.map(|correction| format!("`{correction}`"))
		.collect::<Vec<_>>()
		.join(" or ");
	format!("`{typo}` -> {correction}")
}
