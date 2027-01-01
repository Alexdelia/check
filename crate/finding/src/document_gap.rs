use serde_json::value::RawValue;
use serde_json::{Value, from_str};

use crate::Parser;
use crate::clean_entry::is_clean_entry;
use crate::halted_entry::halted_entry;
use crate::tool::any_json::{self, Understanding};
use crate::tool::sarif_document::Sarif;
use crate::tool::{Output, sarif};

const LENGTH_LIMIT: usize = 200;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Stream {
	Stderr,
	Stdout,
}

pub(crate) fn document_gap(parser: &Parser, document: &str, stream: Stream) -> Option<String> {
	let incomplete = from_str::<Sarif>(document)
		.ok()
		.and_then(|sarif| sarif::incomplete_reason(&sarif).map(str::to_owned));
	incomplete.or_else(|| {
		if *parser == Parser::Json {
			json_gap(document)
		} else {
			is_foreign(parser, document, stream).then(|| shown(document))
		}
	})
}

fn holds_only_number(value: &Value) -> bool {
	match value {
		Value::Array(item_list) => item_list.iter().all(holds_only_number),
		Value::Bool(_) | Value::String(_) => false,
		Value::Null | Value::Number(_) => true,
		Value::Object(field_map) => field_map.values().all(holds_only_number),
	}
}

fn is_foreign(parser: &Parser, document: &str, stream: Stream) -> bool {
	let printed = parser.read_output(Output {
		stderr: "",
		stdout: document,
	});
	if printed.refusal.is_some() || printed.text == document.trim_end() {
		return true;
	}
	stream == Stream::Stderr
		&& printed.finding_list
			!= parser
				.read_output(Output {
					stderr: document,
					stdout: "",
				})
				.finding_list
}

fn is_read(document: &str) -> bool {
	match any_json::understanding(document) {
		Understanding::Finding => true,
		Understanding::Nothing => {
			from_str(document).is_ok_and(|value: Value| holds_only_number(&value))
		}
		Understanding::Unclear => false,
	}
}

fn is_read_item(item: &str) -> bool {
	is_read(item) || is_clean_entry(item)
}

fn json_gap(document: &str) -> Option<String> {
	unread_part(document).map(shown).or_else(|| {
		let value: Value = from_str(document).ok()?;
		halted_entry(&value).as_deref().map(shown)
	})
}

fn shown(document: &str) -> String {
	let line = document.split_whitespace().collect::<Vec<_>>().join(" ");
	match line.get(..line.floor_char_boundary(LENGTH_LIMIT)) {
		Some(start) if start.len() < line.len() => format!("{start} .."),
		_ => line,
	}
}

fn unread_part(document: &str) -> Option<&str> {
	let Ok(item_list) = from_str::<Vec<&RawValue>>(document) else {
		return (!is_read(document)).then_some(document);
	};
	item_list
		.into_iter()
		.map(RawValue::get)
		.find(|item| !is_read_item(item))
}
