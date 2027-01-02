use std::path::Path;

use serde::de::IgnoredAny;
use toml::de::DeTable;
use yaml::{YamlError, document_list, repeated_key_list};

use crate::document_kind::DocumentKind;
use crate::json_key::{JsonFault, fault_list};
use crate::line::line_list;
use crate::locator::{Location, Locator, column_after};
use crate::violation::Violation;

const BYTE_ORDER_MARK: char = '\u{feff}';
const SHOWN_SIZE: usize = 60;

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	let Some(kind) = DocumentKind::of(path) else {
		return Vec::new();
	};
	match str::from_utf8(content) {
		Ok(text) => match kind {
			DocumentKind::Json => json_violation_list(text),
			DocumentKind::Toml => toml_error(text).into_iter().collect(),
			DocumentKind::Yaml => yaml_violation_list(text),
		},
		Err(error) => vec![Violation::at(
			Locator::new(content).locate(error.valid_up_to()),
			"invalid UTF-8",
		)],
	}
}

fn toml_error(text: &str) -> Option<Violation> {
	let error = DeTable::parse(text).err()?;
	let offset = error.span().map_or(0, |span| span.start);
	Some(Violation::at(
		Locator::new(text.as_bytes()).locate(offset),
		first_line(error.message()),
	))
}

fn json_error(text: &str) -> Option<Violation> {
	let error = serde_json::from_str::<IgnoredAny>(text).err()?;
	let line = u32::try_from(error.line()).unwrap_or(u32::MAX);
	let body = line_list(text.as_bytes())
		.find(|read| read.number == line)
		.map_or(&[][..], |read| read.body);
	let column = column_after(body.get(..error.column().saturating_sub(1)).unwrap_or(body));
	let described = error.to_string();
	let message = described
		.rsplit_once(" at line ")
		.map_or(described.as_str(), |(reason, _)| reason);
	Some(Violation::at(
		Location { column, line },
		first_line(message),
	))
}

fn json_violation_list(content: &str) -> Vec<Violation> {
	let text = content.strip_prefix(BYTE_ORDER_MARK).unwrap_or(content);
	if let Some(violation) = json_error(text) {
		return vec![violation];
	}
	let mut locator = Locator::new(text.as_bytes());
	fault_list(text)
		.into_iter()
		.map(|fault| match fault {
			JsonFault::Deep { offset } => Violation::at(
				locator.locate(offset),
				"nests too deep to look for a key that is there twice",
			),
			JsonFault::Twice { line, name, offset } => Violation::at(
				locator.locate(offset),
				format!(
					"the key `{shown}` stands in line {line} already",
					shown = shown_name(&name)
				),
			),
		})
		.collect()
}

fn yaml_violation_list(text: &str) -> Vec<Violation> {
	document_list(text)
		.err()
		.map_or_else(|| repeated_key_list(text), |error| vec![error])
		.iter()
		.map(yaml_violation)
		.collect()
}

fn yaml_violation(error: &YamlError) -> Violation {
	Violation::at(
		Location {
			column: error.column.max(1),
			line: error.line.max(1),
		},
		first_line(&error.message),
	)
}

fn first_line(message: &str) -> &str {
	message.lines().next().unwrap_or_default()
}

fn shown_name(name: &str) -> String {
	let start: String = name.chars().take(SHOWN_SIZE).collect();
	let end = if start.len() < name.len() { ".." } else { "" };
	format!("{shown}{end}", shown = start.escape_debug())
}
