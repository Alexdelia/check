use std::collections::BTreeSet;
use std::iter;

use serde_json::{Map, Value, json};

use crate::check_name::{LENGTH_LIMIT, RESERVED_LIST};
use crate::key::{Key, KeyPlace, takes};
use crate::key_list::KEY_LIST;
use crate::preset_schema::{clash_map, preset_clash, refused_list, without};
use crate::subject::Subject;
use crate::value_kind::ValueKind;
use crate::{preset, preset_name_list};

const CLASH: &str = "clash";
const DEFINITION: &str = "#/definitions/";
const DIALECT: &str = "http://json-schema.org/draft-07/schema#";
const NAME: &str = "^[a-z0-9][a-z0-9._-]*$";
const ORIGIN_LIST: [(&str, Subject); 2] =
	[("command", Subject::Command), ("format", Subject::Format)];
pub const SCHEMA_URL: &str =
	"https://raw.githubusercontent.com/Alexdelia/check/main/doc/check.schema.json";
const SECTION_LIST: [(&str, KeyPlace); 2] = [("hook", KeyPlace::Hook), ("shell", KeyPlace::Shell)];

#[must_use]
pub fn schema() -> Value {
	let check_key_list = selected(Key::is_of_check);
	let definition_map: Map<String, Value> = check_key_list
		.iter()
		.map(|key| (key.name.to_owned(), property(&[key])))
		.chain([(CLASH.to_owned(), clash())])
		.chain(
			clash_map()
				.iter()
				.map(|(refused_list, name)| (name.clone(), preset_clash(refused_list))),
		)
		.collect();
	json!({
		"$id": SCHEMA_URL,
		"$schema": DIALECT,
		"additionalProperties": false,
		"definitions": definition_map,
		"properties": property_map(&selected(|key| key.place == KeyPlace::Root)),
		"title": "check.toml",
		"type": "object",
	})
}

fn check_map() -> Value {
	let clash_name_map = clash_map();
	let of_preset: Map<String, Value> = preset_name_list()
		.into_iter()
		.filter_map(preset)
		.map(|found| {
			let own_clash = clash_name_map.get(&refused_list(found));
			let clash_list: Vec<Value> = iter::once(CLASH)
				.chain(own_clash.map(String::as_str))
				.map(reference)
				.collect();
			let table = check_table(|key| key.is_option_of(found.name), &clash_list);
			(found.name.to_owned(), table)
		})
		.collect();
	json!({
		"type": "object",
		"propertyNames": {
			"pattern": NAME,
			"maxLength": LENGTH_LIMIT,
			"not": { "enum": RESERVED_LIST },
		},
		"properties": of_preset,
		"additionalProperties": check_table(Key::is_an_option, &[reference(CLASH)]),
	})
}

fn check_table(is_option: impl Fn(&Key) -> bool, clash_list: &[Value]) -> Value {
	let shared = selected(Key::is_of_check)
		.into_iter()
		.map(|key| (key.name.to_owned(), reference(key.name)));
	let mut known = property_map(&selected(is_option));
	known.extend(shared);
	json!({
		"type": "object",
		"properties": known,
		"additionalProperties": false,
		"allOf": clash_list,
	})
}

fn clash() -> Value {
	let case_list: Vec<Value> = ORIGIN_LIST
		.iter()
		.map(|&(origin, subject)| {
			let refused_set: BTreeSet<&str> = selected(|key| {
				(key.is_of_check() || key.is_an_option()) && !takes(subject, key.name)
			})
			.iter()
			.map(|key| key.name)
			.collect();
			json!({
				"if": { "required": [origin] },
				"then": without(refused_set),
			})
		})
		.collect();
	json!({ "allOf": case_list })
}

fn property(key_list: &[&Key]) -> Value {
	let mut kind_list: Vec<ValueKind> = Vec::new();
	for key in key_list {
		if !kind_list.contains(&key.value) {
			kind_list.push(key.value);
		}
	}
	let mut found = match kind_list.as_slice() {
		[ValueKind::CheckMap] => check_map(),
		[ValueKind::Section] => section(key_list),
		[only] => only.schema(),
		_ => {
			let choice_list: Vec<Value> = kind_list.iter().map(|kind| kind.schema()).collect();
			json!({ "anyOf": choice_list })
		}
	};
	let text_list: Vec<&str> = key_list.iter().map(|key| key.text).collect();
	if let Some(map) = found.as_object_mut() {
		drop(map.insert("description".to_owned(), json!(text_list.join("; or "))));
	}
	found
}

fn property_map(key_list: &[&Key]) -> Map<String, Value> {
	key_list
		.iter()
		.map(|key| {
			let same_name_list: Vec<&Key> = key_list
				.iter()
				.copied()
				.filter(|other| other.name == key.name)
				.collect();
			(key.name.to_owned(), property(&same_name_list))
		})
		.collect()
}

fn reference(name: &str) -> Value {
	json!({ "$ref": format!("{DEFINITION}{name}") })
}

fn section(key_list: &[&Key]) -> Value {
	let known = SECTION_LIST
		.iter()
		.find(|&&(name, _)| key_list.iter().any(|key| key.name == name))
		.map_or_default(|&(_, place)| property_map(&selected(|key| key.place == place)));
	json!({
		"type": "object",
		"properties": known,
		"additionalProperties": false,
	})
}

fn selected(is_wanted: impl Fn(&Key) -> bool) -> Vec<&'static Key> {
	KEY_LIST.iter().filter(|key| is_wanted(key)).collect()
}
