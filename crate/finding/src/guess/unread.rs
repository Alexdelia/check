use crate::document::{Span, span_iter};
use crate::guess::document_guess::SARIF_KEY;
use crate::tool::sarif::severity_iter;
use crate::tool::sarif_document::Sarif;
use crate::tool::{Output, github, tap};
use crate::{Severity, ToolText};

const GITHUB: &str = "github";
const SARIF: &str = "sarif";
const TAP: &str = "tap";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Unread {
	pub count: usize,
	pub has_error: bool,
	pub parser: &'static str,
}

#[must_use]
pub fn unread(text: &ToolText) -> Option<Unread> {
	let output: Output<'_> = text.output();
	counted(SARIF, sarif_severity_list(output))
		.or_else(|| {
			counted(
				GITHUB,
				github::annotation_iter(output).map(|found| found.severity()),
			)
		})
		.or_else(|| counted(TAP, tap::severity_list(output.stdout)))
}

fn counted(
	parser: &'static str,
	severity_iter: impl IntoIterator<Item = Severity>,
) -> Option<Unread> {
	let (count, has_error) = severity_iter
		.into_iter()
		.filter(|severity| *severity != Severity::Info)
		.fold((0_usize, false), |(count, has_error), severity| {
			(
				count.saturating_add(1),
				has_error || severity == Severity::Error,
			)
		});
	(count > 0).then_some(Unread {
		count,
		has_error,
		parser,
	})
}

fn sarif_severity_list(output: Output<'_>) -> Vec<Severity> {
	let mut severity_list = Vec::new();
	for text in [output.stdout, output.stderr] {
		if !text.contains(SARIF_KEY) {
			continue;
		}
		for span in span_iter(text) {
			if let Span::Document(document) = span
				&& let Ok(sarif) = serde_json::from_str::<Sarif>(document)
			{
				severity_list.extend(severity_iter(&sarif));
			}
		}
	}
	severity_list
}
