use serde::Deserialize;

use crate::byte_text;
use crate::document::position;
use crate::tool::{Output, json};
use crate::{Finding, Parsed};

#[derive(Debug, Deserialize)]
struct File {
	file: String,
	results: Vec<Reported>,
}

#[derive(Debug, Deserialize)]
struct Reported {
	#[serde(default, deserialize_with = "position")]
	column: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	line: Option<u32>,
	message: String,
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	json::parse(output, |report, file: File| {
		let path = byte_text::path(&file.file);
		for reported in file.results {
			report.describe(Finding {
				column: reported.column,
				line: reported.line,
				path: Some(path.clone()),
				..Finding::error(reported.message)
			});
		}
	})
}
