use serde::Deserialize;

use crate::document::position;
use crate::source_path::source_path;
use crate::tool::sarif::{self, Address};
use crate::tool::sarif_document::Sarif;
use crate::tool::{Output, json};
use crate::{Finding, Parsed, Severity};

const FORMAT_RULE: &str = "format";
const UNFORMATTED: &str = "Formatter would have printed the following content:";

#[derive(Debug, Deserialize)]
struct Advice {
	text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Diagnostic {
	#[serde(default)]
	advices: Vec<Advice>,
	category: Option<String>,
	location: Option<Location>,
	message: String,
	severity: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Document {
	Json { diagnostics: Vec<Diagnostic> },
	Sarif(Sarif),
}

#[derive(Debug, Deserialize)]
struct Location {
	path: Option<String>,
	start: Option<Place>,
}

#[derive(Debug, Deserialize)]
struct Place {
	#[serde(default, deserialize_with = "position")]
	column: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	line: Option<u32>,
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	json::parse(output, |report, document| match document {
		Document::Json { diagnostics } => {
			for diagnostic in diagnostics {
				report.describe(finding(diagnostic));
			}
		}
		Document::Sarif(mut sarif) => {
			name_unformatted(&mut sarif);
			sarif::read(&sarif, Address::RawPath, report);
		}
	})
}

fn finding(diagnostic: Diagnostic) -> Finding {
	let place = diagnostic
		.location
		.as_ref()
		.and_then(|location| location.start.as_ref());
	let detail = diagnostic
		.advices
		.iter()
		.filter_map(|advice| advice.text.as_deref())
		.collect::<Vec<_>>()
		.join("\n");
	Finding {
		column: place.and_then(|start| start.column),
		detail: Some(detail),
		line: place.and_then(|start| start.line),
		path: diagnostic
			.location
			.as_ref()
			.and_then(|location| location.path.as_deref())
			.and_then(source_path),
		severity: Severity::from_word(&diagnostic.severity).unwrap_or_default(),
		..Finding::error(message(diagnostic.message))
	}
	.coded(diagnostic.category.unwrap_or_default())
}

fn message(text: String) -> String {
	if text == UNFORMATTED {
		"not formatted".to_owned()
	} else {
		text
	}
}

fn name_unformatted(sarif: &mut Sarif) {
	sarif
		.runs
		.iter_mut()
		.flat_map(|run| run.results.iter_mut().flatten())
		.filter(|result| result.rule_id.as_deref() == Some(FORMAT_RULE))
		.for_each(|result| {
			let text = result.message.text.take();
			result.message.text = text.map(message);
		});
}
