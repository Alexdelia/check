use serde_json::{Value, json};

use crate::document_list;

fn value_of(text: &str) -> Value {
	let document_list = document_list(text).expect(text);
	assert!(document_list.len() <= 1, "{text}: {document_list:?}");
	document_list.first().map_or(Value::Null, Value::from)
}

#[test]
fn name_stands_for_what_it_marks() {
	let text = "\
exclude: &skip ^vendor/
base: &base
  language: system
  types: &type [rust]
list: &list
- a
hooks:
- id: one
  <<: *base
  exclude: *skip # why
- &two
  id: two
  types: *type
- *two
- id: three
  args: [*skip, b]
  language: script
  <<: *base
again: *list
";
	assert_eq!(
		value_of(text),
		json!({
			"exclude": "^vendor/",
			"base": {"language": "system", "types": ["rust"]},
			"list": ["a"],
			"hooks": [
				{"id": "one", "language": "system", "types": ["rust"], "exclude": "^vendor/"},
				{"id": "two", "types": ["rust"]},
				{"id": "two", "types": ["rust"]},
				{"id": "three", "args": ["^vendor/", "b"], "language": "script", "types": ["rust"]},
			],
			"again": ["a"],
		})
	);
}

#[test]
fn name_given_twice_stands_for_the_last_one_before() {
	assert_eq!(
		value_of("- &a 1\n- *a\n- &a 2\n- *a\n"),
		json!([1_i32, 1_i32, 2_i32, 2_i32])
	);
}
