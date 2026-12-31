use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::{Node, Yaml, YamlError, document_list};

fn error_of(text: &str) -> YamlError {
	document_list(text).expect_err(text)
}

fn place_of(text: &str) -> (u32, u32) {
	let error = error_of(text);
	(error.line, error.column)
}

fn value_of(text: &str) -> Value {
	let document_list = document_list(text).expect(text);
	assert!(document_list.len() <= 1, "{text}: {document_list:?}");
	document_list.first().map_or(Value::Null, Value::from)
}

#[test]
fn hook_file_as_people_write_it() {
	let text = r#"---
# every hook
default_stages: [pre-commit, "pre-push"]
exclude: '^it''s/' # why
repos:
- repo: https://example.invalid/hooks
  rev: v1.2.3
  hooks:
    - id: typos
      args: ["--config", 'a, b.toml']
    - id: other
      args:
        - --flag=#1
        - "tab\there"
      pass_filenames: false
      empty:
- repo: local
  hooks: []
"#;
	assert_eq!(
		value_of(text),
		json!({
			"default_stages": ["pre-commit", "pre-push"],
			"exclude": "^it's/",
			"repos": [
				{
					"repo": "https://example.invalid/hooks",
					"rev": "v1.2.3",
					"hooks": [
						{"id": "typos", "args": ["--config", "a, b.toml"]},
						{
							"id": "other",
							"args": ["--flag=#1", "tab\there"],
							"pass_filenames": false,
							"empty": null,
						},
					],
				},
				{"repo": "local", "hooks": []},
			],
		})
	);
}

#[test]
fn text_block_keeps_its_lines() {
	let text = "\
a: | # why
  (?x)^(
    b \"c\"  # part of it

    d\\.e
  )$

f:
  - g: |-
      1
      2
    h: 3
  - >-
    one
    two

    three
";
	assert_eq!(
		value_of(text),
		json!({
			"a": "(?x)^(\n  b \"c\"  # part of it\n\n  d\\.e\n)$\n",
			"f": [{"g": "1\n2", "h": 3_i32}, "one two\nthree"],
		})
	);
}

#[test]
fn text_block_at_the_end_of_a_file_gains_no_line_end() {
	assert_eq!(value_of("a: |\n  b"), json!({"a": "b"}));
	assert_eq!(value_of("a: |\n  b\n"), json!({"a": "b\n"}));
	assert_eq!(value_of("a: >\n  b\n  c"), json!({"a": "b c"}));
	assert_eq!(value_of("a: |+\n  b\n\n"), json!({"a": "b\n\n"}));
}

#[test]
fn text_block_with_its_own_indentation() {
	assert_eq!(
		value_of("a: 1\nb: |2\n    c\n  d\n"),
		json!({"a": 1_i32, "b": "  c\nd\n"})
	);
}

#[test]
fn empty_text_block_holds_nothing() {
	assert_eq!(value_of("a: |\nb: 1\n"), json!({"a": "", "b": 1_i32}));
	assert_eq!(value_of("a: >"), json!({"a": ""}));
}

#[test]
fn json_under_comment_lines() {
	assert_eq!(
		value_of("# generated\n{\"repos\": [\n  {\"a\": \"#1\"}\n]}\n"),
		json!({"repos": [{"a": "#1"}]})
	);
}

#[test]
fn text_without_a_value_holds_no_document() {
	for text in ["", "\n\n", "# only this\n"] {
		assert_eq!(document_list(text), Ok(Vec::new()), "{text:?}");
	}
}

#[test]
fn list_or_map_may_go_over_several_lines() {
	let text = r#"
args: [
  --one,   # the first
  "two, 2",

  'three',
]
map: {id: a, args: [b, {c: 1}],
  "d": 'e', f: , g}
hooks:
  - {id: flow, entry: grep -v x}
  - { id: "other",
      files: "^a\\.b$" }
"#;
	assert_eq!(
		value_of(text),
		json!({
			"args": ["--one", "two, 2", "three"],
			"map": {"id": "a", "args": ["b", {"c": 1_i32}], "d": "e", "f": null, "g": null},
			"hooks": [
				{"id": "flow", "entry": "grep -v x"},
				{"id": "other", "files": "^a\\.b$"},
			],
		})
	);
}

#[test]
fn list_may_close_in_the_column_of_its_key() {
	assert_eq!(
		value_of("a: [\n  b,\n]\nc:\n  d: [\n    e\n  ]\n"),
		json!({"a": ["b"], "c": {"d": ["e"]}})
	);
}

#[test]
fn text_may_go_over_several_lines() {
	let text = r#"
plain: bash -c
  'cd x'
  && y

  z
quoted: "one \
  two
  three\n\x41

  four"
single: 'it''s
  # here'
last: x # why
..."#;
	assert_eq!(
		value_of(text),
		json!({
			"plain": "bash -c 'cd x' && y\nz",
			"quoted": "one two three\nA\nfour",
			"single": "it's # here",
			"last": "x",
		})
	);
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

#[test]
fn key_is_what_is_written() {
	assert_eq!(
		value_of("on: 1\n~: 2\n010: 3\n&a yes: 4\n*a : 5\n\"\": 6\n"),
		json!({"on": 1_i32, "~": 2_i32, "010": 3_i32, "yes": 5_i32, "": 6_i32})
	);
}

#[test]
fn key_that_is_no_text_is_written_as_json() {
	assert_eq!(
		value_of("? [a, 1]\n: b\n? {c: d}\n: e\n"),
		json!({"[\"a\",1]": "b", "{\"c\":\"d\"}": "e"})
	);
}

#[test]
fn last_value_of_a_key_wins_in_the_place_of_the_first() {
	let document_list = document_list("a: 1\nb: 2\na: 3\n").unwrap();
	let [
		Yaml {
			line: 1,
			node: Node::Map(pair_list),
		},
	] = document_list.as_slice()
	else {
		panic!("{document_list:?}");
	};
	let found: Vec<(&str, Value)> = pair_list
		.iter()
		.map(|(name, value)| (name.as_str(), Value::from(value)))
		.collect();
	assert_eq!(found, [("a", json!(3_i32)), ("b", json!(2_i32))]);
}

#[test]
fn own_tag_keeps_its_value() {
	assert_eq!(
		value_of("a: !own yes\nb: !own [c]\nd: !own {e: f}\n"),
		json!({"a": "yes", "b": ["c"], "d": {"e": "f"}})
	);
}

#[test]
fn several_documents_stay_apart() {
	let document_list = document_list("a: 1\n---\n- b\n...\n---\n---\nc\n").unwrap();
	let value_list: Vec<Value> = document_list.iter().map(Value::from).collect();
	assert_eq!(
		value_list,
		[json!({"a": 1_i32}), json!(["b"]), json!(null), json!("c")]
	);
	let line_list: Vec<u32> = document_list.iter().map(|found| found.line).collect();
	assert_eq!(line_list, [1, 3, 5, 7]);
}

#[test]
fn name_of_another_document_is_not_known() {
	assert_eq!(place_of("a: &b 1\n---\na: *b\n"), (3, 4));
}

#[test]
fn value_names_its_line() {
	let document = &document_list("# why\na:\n  - b\n  - c: d\n    e:\n      f\n").unwrap()[0];
	let Some([first, second]) = document.get("a").and_then(Yaml::list) else {
		panic!("{document:?}");
	};
	assert_eq!((document.line, first.line, second.line), (2, 3, 4));
	assert_eq!(second.get("e").map(|found| found.line), Some(6));
}

#[test]
fn byte_order_mark_is_no_part_of_the_first_key() {
	assert_eq!(value_of("\u{feff}a: 1\n"), json!({"a": 1_i32}));
}

#[test]
fn line_ends_of_windows_are_line_ends() {
	assert_eq!(
		value_of("a: |\r\n  b\r\n  c\r\nd: \"e\r\n  f\"\r\n"),
		json!({"a": "b\nc\n", "d": "e f"})
	);
}

#[test]
fn what_is_no_yaml_names_its_place() {
	for (text, line) in [
		("a: *lost\n", 1),
		("a: 1\nb: {c: 1\n", 2),
		("a: b: c\n", 1),
		("a: \"b\\.c\"\n", 1),
		("a: 'open\n", 1),
		("a: 1\n    b: 2\n", 2),
		("a: 1\n- b\n", 2),
		("a:\n\t- b\n", 2),
		("a: [b, c\nd: e\n", 2),
		("a: @b\n", 1),
		("a: `b`\n", 1),
		("- a\nb\n", 2),
	] {
		let error = error_of(text);
		assert_eq!(error.line, line, "{text:?}: {error}");
		assert!(error.column > 0, "{text:?}: {error}");
		assert!(!error.message.is_empty(), "{text:?}: {error}");
	}
}

#[test]
fn control_character_is_no_text() {
	for (text, place) in [
		("a: b\u{0}c\n", (1, 5)),
		("a: \"b\u{1}c\"\n", (1, 6)),
		("a: |\n  b\u{7}\n", (2, 3)),
		("# \u{8}\n", (1, 3)),
		("a: 1\nb: c\u{1b}[0m\n", (2, 4)),
		("a: b\u{7f}\n", (1, 4)),
	] {
		assert_eq!(place_of(text), place, "{text:?}");
	}
}

#[test]
fn names_that_repeat_too_much_are_refused() {
	let mut text = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
	for level in 1_u32..9 {
		let below = level.saturating_sub(1);
		let name_list = vec![format!("*a{below}"); 10].join(", ");
		writeln!(text, "a{level}: &a{level} [{name_list}]").unwrap();
	}
	let error = error_of(&text);
	assert_eq!(error.message, "names repeat more than 1 million values");
	assert_eq!(error.line, 6, "{error}");
}

#[test]
fn names_that_nest_too_deep_are_refused() {
	let mut text = "a0: &a0 [x]\n".to_owned();
	for level in 1_u32..600 {
		let below = level.saturating_sub(1);
		writeln!(text, "a{level}: &a{level} [*a{below}]").unwrap();
	}
	let error = error_of(&text);
	assert_eq!(error.message, "names nest more than 512 levels");
	assert_eq!(error.line, 511, "{error}");
}

#[test]
fn levels_without_an_end_are_refused() {
	for (open, close) in [("[", "]"), ("{a: ", "}"), ("- ", "")] {
		let whole = |count| format!("{}{}", open.repeat(count), close.repeat(count));
		assert!(document_list(&whole(100)).is_ok(), "{open}");
		assert_eq!(place_of(&whole(100_000)).0, 1, "{open}");
	}
}

#[test]
fn name_inside_of_what_it_marks_is_refused() {
	for text in ["&a [*a]\n", "&a {b: *a}\n", "a: &b\n  c: *b\n"] {
		assert_eq!(
			error_of(text).message,
			"a name cannot stand inside of what it marks",
			"{text:?}"
		);
	}
}
