use serde::Deserialize;

use crate::document::position;
use crate::replacement::{self, Replacement};
use crate::source_path::source_path;
use crate::tool::{Output, json};
use crate::{Finding, Parsed, Severity};

const SAFE: &str = "safe";

#[derive(Debug, Deserialize)]
struct Edit {
	content: Option<String>,
	end_location: Place,
	location: Place,
}

#[derive(Debug, Deserialize)]
struct Fix {
	applicability: Option<String>,
	edits: Vec<Edit>,
	message: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Place {
	#[serde(default, deserialize_with = "position")]
	column: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	row: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct Violation {
	code: Option<String>,
	filename: Option<String>,
	fix: Option<Fix>,
	location: Option<Place>,
	message: String,
	severity: Option<String>,
}

impl Fix {
	fn is_safe(&self) -> bool {
		self.applicability
			.as_ref()
			.is_none_or(|word| word.eq_ignore_ascii_case(SAFE))
	}
}

impl Place {
	fn pair(&self) -> (u32, u32) {
		(self.row.unwrap_or(1), self.column.unwrap_or(1))
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	json::parse(output, |report, violation_list: Vec<Violation>| {
		for violation in violation_list {
			report.describe(finding(violation));
		}
	})
}

fn finding(violation: Violation) -> Finding {
	let place = violation.location.unwrap_or_default();
	let finding = Finding {
		code: violation.code,
		column: place.column,
		is_repairable: violation.fix.as_ref().is_some_and(Fix::is_safe),
		line: place.row,
		path: violation.filename.as_deref().and_then(source_path),
		severity: violation
			.severity
			.as_deref()
			.and_then(Severity::from_word)
			.unwrap_or_default(),
		..Finding::error(violation.message)
	};
	match violation.fix {
		Some(fix) => {
			let detail = suggestion(&fix, &finding);
			finding.detailed(detail)
		}
		None => finding,
	}
}

fn suggestion(fix: &Fix, finding: &Finding) -> String {
	let replacement_list: Vec<_> = fix
		.edits
		.iter()
		.map(|edit| Replacement {
			end: edit.end_location.pair(),
			path: None,
			start: edit.location.pair(),
			text: edit.content.as_deref().unwrap_or_default(),
		})
		.collect();
	replacement::describe(
		fix.message.as_deref().unwrap_or_default(),
		&replacement_list,
		finding,
	)
}
