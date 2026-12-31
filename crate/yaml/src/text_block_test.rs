use serde_json::json;

use crate::test_support::value_of;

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
