use crate::Policy::Syntax;
use crate::test_support::{assert_accepted, report};

#[test]
fn a_key_that_is_there_twice_is_told_with_its_first_line() {
	assert_eq!(
		report(
			&Syntax,
			"a.json",
			"{\n\t\"a\": 1,\n\t\"b\": {\"a\": 1, \"a\": 2},\n\t\"\\u0061\": [1]\n}\n"
		),
		[
			"3:16: the key `a` stands in line 3 already",
			"4:2: the key `a` stands in line 2 already"
		]
	);
}

#[test]
fn a_value_or_another_object_is_no_second_key() {
	assert_accepted(
		&Syntax,
		"a.json",
		&[
			"{\"a\": \"a\", \"b\": [\"a\", \"a\", {\"a\": 1}, {\"a\": 1}]}",
			"[{\"a\": {\"a\": {\"a\": \"}\"}}}, \"{\", \"a\\\\\", \"a\\\"\"]",
			"{\"\": 1, \" \": 2, \"A\": 3, \"a\": 4}",
			"{\"\\ud800\": 1, \"\\udc00\": 2}",
		],
	);
}

#[test]
fn levels_without_an_end_are_told_and_end() {
	let deep = ["{\"a\":".repeat(20_000), "1".to_owned(), "}".repeat(20_000)].concat();
	let told = report(&Syntax, "a.json", deep);
	assert_eq!(told.len(), 1, "{told:?}");
	assert!(told[0].ends_with("twice"), "{told:?}");
}
