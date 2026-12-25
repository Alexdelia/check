use std::iter;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::matcher::Matcher;
use crate::replacement::{self, Replacement};
use crate::source_path::source_path;
use crate::{Finding, Severity};

const APPLICABLE: &str = "MachineApplicable";

static COMPILER_ERROR: LazyLock<Matcher> = LazyLock::new(|| Matcher::new("^E[0-9]{4}$"));
static NOISE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"on by default$|implied by|^requested on the command line|^the lint level is defined",
		r"|^not found in this scope$",
		r"|^for further information visit|^to override|^some arguments are omitted",
		r#"|^use `--verbose`|" ""#,
	))
});
static SUMMARY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(
		"^aborting due to |^[0-9]+ warnings? emitted|^Some errors have detailed|^For more information about",
	)
});

#[derive(Debug, Deserialize)]
pub(crate) struct Code {
	code: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Diagnostic {
	#[serde(default)]
	children: Vec<Self>,
	code: Option<Code>,
	level: String,
	message: String,
	rendered: Option<String>,
	#[serde(default)]
	spans: Vec<Span>,
}

#[derive(Debug, Deserialize)]
struct Expansion {
	span: Span,
}

#[derive(Debug, Deserialize)]
struct Span {
	column_end: u32,
	column_start: u32,
	expansion: Option<Box<Expansion>>,
	file_name: String,
	is_primary: bool,
	label: Option<String>,
	line_end: u32,
	line_start: u32,
	suggested_replacement: Option<String>,
	suggestion_applicability: Option<String>,
}

impl Diagnostic {
	fn detail(&self, finding: &Finding) -> String {
		let is_spanless = self.spans.is_empty();
		let help = self.useful_child_list("help").map(|child| {
			let replacement_list: Vec<_> =
				child.spans.iter().filter_map(Span::replacement).collect();
			replacement::describe(&child.message, &replacement_list, finding)
		});
		let note = self
			.useful_child_list("note")
			.filter(|child| is_spanless || is_type_comparison(&child.message))
			.map(|child| child.message.clone());
		let label = self
			.spans
			.iter()
			.filter_map(|span| span.labelled(finding, &self.message));
		let macro_place = self.primary().and_then(Span::macro_place);
		help.chain(note)
			.chain(label)
			.chain(macro_place)
			.collect::<Vec<_>>()
			.join("\n")
	}

	pub(crate) fn finding(&self) -> Option<Finding> {
		let severity = self.severity()?;
		let is_summary = self.code.is_none()
			&& self.spans.is_empty()
			&& SUMMARY.capture(&self.message).is_some();
		if is_summary {
			return None;
		}
		let base = Finding {
			code: self.code.as_ref().map(|code| code.code.clone()),
			is_repairable: self.is_repairable(),
			severity,
			..Finding::error(self.whole_message())
		};
		let finding = match self.primary().map(Span::outermost_in_project) {
			Some(span) => Finding {
				column: Some(span.column_start),
				line: Some(span.line_start),
				path: source_path(&span.file_name),
				..base
			},
			None => base,
		};
		let detail = self.detail(&finding);
		Some(finding.detailed(detail))
	}

	pub(crate) fn into_text(self) -> Result<String, String> {
		self.rendered.ok_or(self.message)
	}

	fn is_repairable(&self) -> bool {
		let stops_the_build = self
			.code
			.as_ref()
			.is_some_and(|code| COMPILER_ERROR.capture(&code.code).is_some());
		!stops_the_build
			&& self
				.children
				.iter()
				.flat_map(|child| &child.spans)
				.any(Span::is_applicable)
	}

	fn primary(&self) -> Option<&Span> {
		self.spans.iter().find(|span| span.is_primary)
	}

	fn severity(&self) -> Option<Severity> {
		if self.level.starts_with("error") {
			Some(Severity::Error)
		} else {
			(self.level == "warning").then_some(Severity::Warning)
		}
	}

	fn useful_child_list(&self, level: &str) -> impl Iterator<Item = &Self> {
		self.children
			.iter()
			.filter(move |child| child.level == level)
			.filter(|child| NOISE.capture(&child.message).is_none())
	}

	fn whole_message(&self) -> String {
		let message = &self.message;
		match self.primary().and_then(Span::expectation) {
			Some(label) if !message.contains("expected") => format!("{message}: {label}"),
			_ => message.clone(),
		}
	}
}

impl Span {
	fn expectation(&self) -> Option<&str> {
		self.label
			.as_deref()
			.filter(|label| label.starts_with("expected "))
	}

	fn is_applicable(&self) -> bool {
		self.suggested_replacement.is_some()
			&& self.suggestion_applicability.as_deref() == Some(APPLICABLE)
	}

	fn is_in_project(&self) -> bool {
		!self.file_name.starts_with(['/', '<'])
	}

	fn labelled(&self, finding: &Finding, message: &str) -> Option<String> {
		let label = self
			.label
			.as_deref()
			.filter(|label| !label.is_empty() && NOISE.capture(label).is_none())?;
		let is_known =
			self.is_primary && self.expectation().is_some() && !message.contains("expected");
		if is_known || !self.is_in_project() {
			return None;
		}
		let line = self.line_start;
		let column = self.column_start;
		let is_same_place = finding.line == Some(line) && finding.column == Some(column);
		let is_same_file = finding.path == source_path(&self.file_name);
		Some(match (is_same_file, is_same_place) {
			(true, true) => label.to_owned(),
			(true, false) => format!("{line}:{column}: {label}"),
			(false, _) => format!("{path}:{line}:{column}: {label}", path = self.file_name),
		})
	}

	fn macro_place(&self) -> Option<String> {
		(self.expansion.is_some() && self.is_in_project()).then(|| {
			format!(
				"in the macro at {path}:{line}:{column}",
				path = self.file_name,
				line = self.line_start,
				column = self.column_start,
			)
		})
	}

	fn outermost_in_project(&self) -> &Self {
		let expansion_list: Vec<&Self> = iter::successors(Some(self), |span| {
			span.expansion.as_deref().map(|expansion| &expansion.span)
		})
		.collect();
		expansion_list
			.iter()
			.rev()
			.find(|span| span.is_in_project())
			.or_else(|| expansion_list.last())
			.map_or(self, |span| *span)
	}

	fn replacement(&self) -> Option<Replacement<'_>> {
		Some(Replacement {
			end: (self.line_end, self.column_end),
			path: Some(&self.file_name),
			start: (self.line_start, self.column_start),
			text: self.suggested_replacement.as_deref()?,
		})
	}
}

fn is_type_comparison(message: &str) -> bool {
	message.contains("expected ") && message.contains("found ")
}
