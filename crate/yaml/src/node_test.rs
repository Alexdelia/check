use proptest::prelude::*;
use serde_json::{Value, json};

use crate::{Node, Yaml, document_list, key_fault_list};

fn any_value() -> impl Strategy<Value = Value> {
	let leaf = prop_oneof![
		Just(Value::Null),
		any::<bool>().prop_map(Value::from),
		any::<i64>().prop_map(Value::from),
		any::<String>().prop_map(Value::from),
	];
	leaf.prop_recursive(4, 64, 8, |inner| {
		prop_oneof![
			prop::collection::vec(inner.clone(), 0..8).prop_map(Value::from),
			prop::collection::btree_map("[a-z]{0,4}", inner, 0..8)
				.prop_map(|map| Value::Object(map.into_iter().collect())),
		]
	})
}

#[test]
fn part_is_found_by_name_and_kind() {
	let whole = &document_list("a: [b]\nc: d\n").unwrap()[0];
	assert_eq!(whole.get("c").and_then(Yaml::text), Some("d"));
	assert_eq!(
		whole
			.get("a")
			.and_then(Yaml::list)
			.map(|list| list.iter().map(Yaml::text).collect::<Vec<_>>()),
		Some(vec![Some("b")])
	);
	assert_eq!(whole.get("e"), None);
	assert_eq!(whole.list(), None);
	assert_eq!(whole.text(), None);
	assert_eq!(whole.get("c").and_then(|found| found.get("d")), None);
	assert_eq!(whole.get("c").and_then(Yaml::list), None);
}

#[test]
fn value_of_each_kind() {
	let leaf = |node| Yaml { line: 1, node };
	let whole = leaf(Node::Map(vec![
		("a".to_owned(), leaf(Node::Null)),
		("b".to_owned(), leaf(Node::Flag(true))),
		("c".to_owned(), leaf(Node::Number(-1))),
		(
			"d".to_owned(),
			leaf(Node::List(vec![leaf(Node::Text("e".to_owned()))])),
		),
	]));
	assert_eq!(
		Value::from(&whole),
		json!({"a": null, "b": true, "c": -1_i32, "d": ["e"]})
	);
}

proptest! {
	#[test]
	fn json_is_read_as_what_it_is(value in any_value()) {
		let text = value.to_string();
		let found = document_list(&text);
		prop_assert_eq!(found.map(|list| Value::from(&list[0])), Ok(value));
		prop_assert_eq!(key_fault_list(&text), Ok(Vec::new()));
	}

	#[test]
	fn no_text_ends_the_program(text in "[-a:\\[\\]{},&*!|>'\"%@#? \n\t\r\u{feff}\u{e9}0~<]{0,64}") {
		let line_count = text.split(['\n', '\r']).count();
		let fault_list = key_fault_list(&text).unwrap_or_else(|error| vec![error]);
		let error_list = document_list(&text).err().into_iter().chain(fault_list);
		for error in error_list {
			prop_assert!(error.column > 0, "{}", error);
			prop_assert!((1..=line_count).contains(&usize::try_from(error.line)?), "{}", error);
		}
	}
}
