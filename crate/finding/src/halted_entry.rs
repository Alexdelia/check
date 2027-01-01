use serde_json::{Map, Value};

use crate::clean_entry::is_clean_entry;
use crate::key_word::{names_end, names_halt};
use crate::tool::any_json::{self, Understanding};
use crate::tool::json_key::Role;

pub(crate) fn halted_entry(value: &Value) -> Option<String> {
	match value {
		Value::Array(item_list) => item_list.iter().find_map(|item| {
			halted_entry(item).or_else(|| is_unjudged_file(item).then(|| item.to_string()))
		}),
		Value::Object(field_map) => {
			if field_map.iter().any(|(key, field)| tells_halt(key, field)) {
				return Some(value.to_string());
			}
			field_map
				.iter()
				.filter(|(key, _)| Role::of(key) != Role::Catalog)
				.find_map(|(_, field)| halted_entry(field))
		}
		Value::Bool(_) | Value::Null | Value::Number(_) | Value::String(_) => None,
	}
}

fn is_unjudged_file(item: &Value) -> bool {
	let text = item.to_string();
	item.as_object().is_some_and(names_file_without_finding)
		&& any_json::understanding(&text) == Understanding::Nothing
		&& !is_clean_entry(&text)
}

fn names_file_without_finding(field_map: &Map<String, Value>) -> bool {
	field_map.keys().any(|key| Role::of(key) == Role::File)
		&& field_map
			.values()
			.any(|field| field.as_array().is_some_and(Vec::is_empty))
}

fn tells_halt(key: &str, field: &Value) -> bool {
	match field {
		Value::Bool(true) => names_halt(key),
		Value::Bool(false) => names_end(key),
		Value::String(text) => Role::of(key) == Role::State && names_halt(text),
		Value::Array(_) | Value::Null | Value::Number(_) | Value::Object(_) => false,
	}
}
