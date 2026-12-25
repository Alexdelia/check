use serde_json::{Value, json};

use crate::preset::jsonc::parsed;

#[test]
fn comment_and_trailing_comma_are_left_out() {
	let text = concat!(
		"\u{feff}// first\n",
		"{\n\t\"a\": [true, null, /* end */ ],\n",
		"\t/* \"b\": 1, **/\n",
		"\t\"c\": \"// no, comment ,] \\\" /* \", // last\n}\n",
	);

	assert_eq!(
		parsed(text),
		Some(json!({ "a": [true, null], "c": "// no, comment ,] \" /* " }))
	);
}

#[test]
fn empty_text_holds_nothing_and_a_broken_one_is_refused() {
	assert_eq!(parsed(" // only\n"), Some(Value::Null));
	for text in ["{", "{ \"a\" 1 }", "[1 2]", "/", "{ \"a\": \"b }"] {
		assert_eq!(parsed(text), None, "{text}");
	}
}
