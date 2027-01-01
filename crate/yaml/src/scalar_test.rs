use crate::{Node, document_list};

fn node_of(text: &str) -> Node {
	let mut document_list = document_list(&format!("- {text}\n")).expect(text);
	let Some(Node::List(mut list)) = document_list.pop().map(|found| found.node) else {
		panic!("{text}");
	};
	list.remove(0).node
}

#[test]
fn plain_word_means_what_it_meant_in_yaml_1_1() {
	for text in [
		"on", "On", "ON", "true", "True", "TRUE", "yes", "Yes", "YES",
	] {
		assert_eq!(node_of(text), Node::Flag(true), "{text}");
	}
	for text in [
		"false", "False", "FALSE", "no", "No", "NO", "off", "Off", "OFF",
	] {
		assert_eq!(node_of(text), Node::Flag(false), "{text}");
	}
	for text in ["", "~", "null", "Null", "NULL"] {
		assert_eq!(node_of(text), Node::Null, "{text}");
	}
}

#[test]
fn number_is_what_prints_the_same_way() {
	for (text, number) in [
		("0", 0_i64),
		("42", 42_i64),
		("-7", -7_i64),
		("9223372036854775807", i64::MAX),
	] {
		assert_eq!(node_of(text), Node::Number(number), "{text}");
	}
	for text in [
		"+1",
		"-0",
		"0.1",
		"007",
		"0o17",
		"0x1f",
		"12:30",
		"1_000",
		"1e3",
		"5357e18",
		"9223372036854775808",
		"2001-01-01",
		".inf",
	] {
		assert_eq!(node_of(text), Node::Text(text.to_owned()), "{text}");
	}
}

#[test]
fn other_plain_word_is_text() {
	for text in [
		"=", "n", "nO", "tRUE", "y", "yess", "nil", "none", "v1.0", "a#b",
	] {
		assert_eq!(node_of(text), Node::Text(text.to_owned()), "{text}");
	}
}

#[test]
fn quoted_word_is_text() {
	for (text, wanted) in [
		("'yes'", "yes"),
		("\"1\"", "1"),
		("''", ""),
		("\"~\"", "~"),
		("|-\n  true", "true"),
		(">-\n  2", "2"),
	] {
		assert_eq!(node_of(text), Node::Text(wanted.to_owned()), "{text}");
	}
}

#[test]
fn tag_of_yaml_decides_over_the_quotes() {
	for (text, wanted) in [
		("! yes", Node::Text("yes".to_owned())),
		("!!bool 'yes'", Node::Flag(true)),
		("!!float 1.5", Node::Text("1.5".to_owned())),
		("!!int \"3\"", Node::Number(3)),
		("!!null ''", Node::Null),
		("!!str 1", Node::Text("1".to_owned())),
		("!!str yes", Node::Text("yes".to_owned())),
		("!<tag:yaml.org,2002:str> no", Node::Text("no".to_owned())),
	] {
		assert_eq!(node_of(text), wanted, "{text}");
	}
}
