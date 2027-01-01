use serde_json::{Value, from_str};

use crate::key_word::names_trouble;
use crate::tool::json_key::Role;
use crate::tool::json_state::State;

const SKIPPED: &str = "skipped";

pub(crate) fn is_clean_entry(item: &str) -> bool {
	let Ok(Value::Object(field_map)) = from_str(item) else {
		return false;
	};
	let has_empty_list = field_map
		.values()
		.any(|value| value.as_array().is_some_and(Vec::is_empty));
	has_empty_list && field_map.iter().all(|(key, value)| is_harmless(key, value))
}

fn is_harmless(key: &str, value: &Value) -> bool {
	let role = Role::of(key);
	match value {
		_ if role == Role::Catalog => true,
		Value::Array(item_list) => item_list.iter().all(|item| is_harmless(key, item)),
		Value::Bool(true) => role == Role::State,
		Value::Bool(false) => names_trouble(key),
		Value::Null => true,
		Value::Number(number) => number.as_u64() == Some(0) || !names_trouble(key),
		Value::Object(field_map) => field_map
			.iter()
			.all(|(inner, field)| is_harmless(inner, field)),
		Value::String(text) => {
			text.trim().is_empty()
				|| matches!(role, Role::File | Role::Name)
				|| (role == Role::State && says_passed(text))
		}
	}
}

fn says_passed(text: &str) -> bool {
	State::of(text) == Some(State::Passed) && !text.trim().eq_ignore_ascii_case(SKIPPED)
}
