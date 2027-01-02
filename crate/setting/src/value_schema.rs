use std::iter;

use finding::Parser;
use serde_json::{Value, json};

use crate::decided_variable::DECIDED_LIST;
use crate::preset_name_list;
use crate::value_kind::ValueKind;
use crate::value_reader::{EXIT_LIMIT, stage_name_list};

const ABSOLUTE: &str = "^/";
const ANY_TEXT: &str = "^[^\\u0000]*$";
const BRANCH: &str = r"^[^\s-]\S*$";
const BYTE_SIZE: &str = r"^0*[1-9][0-9]*\s*(([kKmMgG][iI]?)?[bB])?$";
const DURATION: &str = "^0*[1-9][0-9]*[smhd]$";
const FILLED: &str = "^[^\\u0000]*[^\\s\\u0000][^\\u0000]*$";
const LEADS_OUT: &str = r"(^|/)\.\.(/|$)";
const MARKER: &str = r"^[^*?\[\\\]{}]+$";
const NEGATED: &str = "^!";
const NO_MARKER: &str = r"^/|(^|/)\.\.(/|$)|^(\./+)*\.?$|^\s*$";
const VARIABLE: &str = r"^[^=\s]+$";
const VARIABLE_KEY: &str = "^[^=]+$";
const VERSION: &str = r"^[0-9]+(\.[0-9]+){0,2}$";

impl ValueKind {
	pub(crate) fn schema(self) -> Value {
		match self {
			Self::Boolean => json!({ "type": "boolean" }),
			Self::Branch => matching(BRANCH),
			Self::ByteSize => json!({ "anyOf": [count(), matching(BYTE_SIZE)] }),
			Self::Cache => json!({ "anyOf": [{ "type": "boolean" }, matching(DURATION)] }),
			Self::CheckMap | Self::Section => json!({ "type": "object" }),
			Self::Choice(name_list) => json!({ "enum": name_list }),
			Self::Command => command(),
			Self::Count => count(),
			Self::Duration => matching(DURATION),
			Self::EnvironmentMap => environment(),
			Self::Exclusion => path_choice(true),
			Self::ExitList => {
				filled_list(&json!({ "type": "integer", "minimum": 0, "maximum": EXIT_LIMIT }))
			}
			Self::FileList => path_choice(false),
			Self::FilledText | Self::Regex => json!({ "type": "string", "minLength": 1 }),
			Self::FilledTextList => filled_list(&json!({ "type": "string", "minLength": 1 })),
			Self::Input => {
				json!({ "anyOf": [list(&matching(ANY_TEXT)), { "enum": ["recorded"] }] })
			}
			Self::Marker => marker(),
			Self::NameList => unique_list(&matching(FILLED)),
			Self::NixSource => json!({ "anyOf": [{ "type": "boolean" }, inside_path()] }),
			Self::OutsidePath => outside_path(),
			Self::OutsidePathList => unique_list(&outside_path()),
			Self::Parser => parser(),
			Self::Path => inside_path(),
			Self::PatternList => pattern_list(),
			Self::Percentage => json!({ "type": "number", "minimum": 0, "maximum": 100 }),
			Self::PresetList => unique_list(&json!({ "enum": preset_name_list() })),
			Self::ReplacementList => filled_list(&json!({ "type": "object" })),
			Self::Stage => json!({ "enum": stage_name_list() }),
			Self::StringList => list(&matching(ANY_TEXT)),
			Self::Text => matching(FILLED),
			Self::VariableList => list(&matching(VARIABLE)),
			Self::VariantList => filled_list(&list(&matching(ANY_TEXT))),
			Self::Version => matching(VERSION),
		}
	}
}

fn command() -> Value {
	json!({
		"type": "array",
		"items": [matching(FILLED)],
		"additionalItems": matching(ANY_TEXT),
		"minItems": 1,
	})
}

fn count() -> Value {
	json!({ "type": "integer", "minimum": 1 })
}

fn environment() -> Value {
	json!({
		"type": "object",
		"propertyNames": { "pattern": VARIABLE_KEY, "not": { "enum": DECIDED_LIST } },
		"additionalProperties": matching(ANY_TEXT),
	})
}

fn filled_list(element: &Value) -> Value {
	json!({ "type": "array", "items": element, "minItems": 1 })
}

fn inside_path() -> Value {
	json!({
		"type": "string",
		"minLength": 1,
		"pattern": ANY_TEXT,
		"not": { "anyOf": [{ "pattern": ABSOLUTE }, { "pattern": LEADS_OUT }] },
	})
}

fn list(element: &Value) -> Value {
	json!({ "type": "array", "items": element })
}

fn marker() -> Value {
	json!({ "type": "string", "pattern": MARKER, "not": { "pattern": NO_MARKER } })
}

fn matching(pattern: &str) -> Value {
	json!({ "type": "string", "pattern": pattern })
}

fn outside_path() -> Value {
	json!({
		"type": "string",
		"minLength": 1,
		"pattern": ANY_TEXT,
		"anyOf": [{ "pattern": ABSOLUTE }, { "not": { "pattern": LEADS_OUT } }],
	})
}

fn parser() -> Value {
	json!({ "anyOf": [
		{ "enum": Parser::name_list() },
		{
			"type": "object",
			"properties": { "pattern": matching(FILLED) },
			"required": ["pattern"],
			"additionalProperties": false,
		},
	] })
}

fn path_choice(may_be_empty: bool) -> Value {
	let chooses = json!({ "contains": { "not": { "type": "string", "pattern": NEGATED } } });
	let empty = may_be_empty.then(|| json!({ "maxItems": 0_i32 }));
	let accepted: Vec<Value> = iter::once(chooses).chain(empty).collect();
	json!({
		"type": "array",
		"items": { "anyOf": [
			matching(ANY_TEXT),
			{
				"type": "object",
				"properties": { "regex": matching(ANY_TEXT) },
				"required": ["regex"],
				"additionalProperties": false,
			},
		] },
		"anyOf": accepted,
	})
}

fn pattern_list() -> Value {
	json!({
		"type": "array",
		"items": matching(ANY_TEXT),
		"anyOf": [{ "maxItems": 0 }, { "contains": { "not": { "pattern": NEGATED } } }],
	})
}

fn unique_list(element: &Value) -> Value {
	json!({ "type": "array", "items": element, "uniqueItems": true })
}
