use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Table;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct TaploConfig {
	exclude: Option<Vec<String>>,
	formatting: Option<Formatting>,
	include: Option<Vec<String>>,
	plugins: Option<BTreeMap<String, Table>>,
	rule: Option<Vec<Rule>>,
	schema: Option<Schema>,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(try_from = "String")]
struct Address(String);

#[derive(Debug, Deserialize, Eq, PartialEq)]
struct Formatting {
	align_comments: Option<bool>,
	align_entries: Option<bool>,
	align_single_comments: Option<bool>,
	allowed_blank_lines: Option<usize>,
	array_auto_collapse: Option<bool>,
	array_auto_expand: Option<bool>,
	array_trailing_comma: Option<bool>,
	column_width: Option<usize>,
	compact_arrays: Option<bool>,
	compact_entries: Option<bool>,
	compact_inline_tables: Option<bool>,
	crlf: Option<bool>,
	indent_entries: Option<bool>,
	indent_string: Option<String>,
	indent_tables: Option<bool>,
	inline_table_expand: Option<bool>,
	reorder_arrays: Option<bool>,
	reorder_inline_tables: Option<bool>,
	reorder_keys: Option<bool>,
	trailing_newline: Option<bool>,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Rule {
	exclude: Option<Vec<String>>,
	formatting: Option<Formatting>,
	include: Option<Vec<String>>,
	keys: Option<Vec<String>>,
	name: Option<String>,
	schema: Option<Schema>,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Schema {
	enabled: Option<bool>,
	path: Option<String>,
	url: Option<Address>,
}

impl TryFrom<String> for Address {
	type Error = String;

	fn try_from(text: String) -> Result<Self, Self::Error> {
		let has_scheme = text.split_once(':').is_some_and(|(scheme, _)| {
			scheme.starts_with(|first: char| first.is_ascii_alphabetic())
		});
		if has_scheme {
			Ok(Self(text))
		} else {
			Err(format!("\"{text}\" is no absolute URL"))
		}
	}
}
