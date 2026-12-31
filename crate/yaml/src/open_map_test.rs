use serde_json::{Value, json};

use crate::document_list;

fn value_of(text: &str) -> Value {
	Value::from(&document_list(text).expect(text)[0])
}

#[test]
fn list_of_maps_is_merged_in_order() {
	let text = "\
one: &one {a: 1, b: 1}
two: &two {b: 2, c: 2, d: 2}
block:
  <<: [*one, *two]
  d: 3
flow: {d: 3, <<: [*one, *two]}
";
	let wanted = json!({"a": 1_i32, "b": 1_i32, "c": 2_i32, "d": 3_i32});
	let value = value_of(text);
	assert_eq!(value["block"], wanted);
	assert_eq!(value["flow"], wanted);
}

#[test]
fn second_merge_wins_over_the_first() {
	assert_eq!(
		value_of("<<: {a: 1, b: 1}\n<<: {b: 2, c: 2}\n"),
		json!({"a": 1_i32, "b": 2_i32, "c": 2_i32})
	);
}

#[test]
fn merged_map_brings_what_it_merged_itself() {
	assert_eq!(
		value_of("a: &a {b: 1}\nc: &c {<<: *a, d: 2}\ne: {<<: *c}\n")["e"],
		json!({"b": 1_i32, "d": 2_i32})
	);
}

#[test]
fn merge_of_what_is_no_map_names_the_key() {
	for text in [
		"a: 1\n<<: word\n",
		"a: 1\n<<: [word]\n",
		"a: 1\n<<:\n",
		"a: 1\n<<: [[{b: 1}]]\n",
	] {
		let error = document_list(text).expect_err(text);
		assert_eq!(error.message, "`<<` takes a map or a list of maps");
		assert_eq!((error.line, error.column), (2, 1), "{text}");
	}
}

#[test]
fn quoted_merge_word_is_a_key() {
	assert_eq!(
		value_of("\"<<\": {a: 1}\n'b': 2\n"),
		json!({"<<": {"a": 1_i32}, "b": 2_i32})
	);
}
