use serde_json::{Value, json};

use super::yaml_text::read_yaml;

fn read(text: &str) -> (Value, Vec<String>) {
	let reading = read_yaml(text);
	let cause_list = reading
		.lost_list
		.into_iter()
		.map(|lost| lost.cause)
		.collect();
	(reading.value, cause_list)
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
	let (value, cause_list) = read(text);
	assert_eq!(cause_list, [""; 0]);
	assert_eq!(value["block"], wanted);
	assert_eq!(value["flow"], wanted);
}

#[test]
fn merge_of_what_is_no_map_is_told() {
	let text = "\
repos:
- repo: local
  hooks:
  - id: kept
  - id: text
    <<: word
  - {id: flow, <<: [word]}
  - id: nothing
    <<:
";
	let (value, cause_list) = read(text);
	assert_eq!(value["repos"][0]["hooks"], json!([{"id": "kept"}]));
	assert_eq!(cause_list.len(), 3, "{cause_list:?}");
}

#[test]
fn byte_order_mark_is_no_part_of_the_first_key() {
	assert_eq!(read("\u{feff}a: 1\n"), (json!({"a": 1_i32}), Vec::new()));
}
