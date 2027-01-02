use std::fmt::Write as _;

use crate::key_fault_list;

fn told(text: &str) -> Vec<String> {
	key_fault_list(text)
		.expect(text)
		.iter()
		.map(ToString::to_string)
		.collect()
}

#[test]
fn repeated_key_names_both_lines() {
	assert_eq!(
		told("a: 1\nb:\n  c: 1\n  d: 2\n  'c': 3\na: 4\na: 5\n"),
		[
			"5:3: the key `c` stands in line 3 already",
			"6:1: the key `a` stands in line 1 already",
			"7:1: the key `a` stands in line 6 already",
		]
	);
}

#[test]
fn key_in_another_map_is_no_repetition() {
	for text in [
		"- a: 1\n- a: 2\n",
		"a:\n  a:\n    a: 1\n",
		"a: 1\n---\na: 2\n",
		"a: a\nb: a\n",
		"a: [a, a]\n",
		"{a: {b: 1}, c: {b: 1}}\n",
		"? [a]\n: 1\n? [a, b]\n: 2\nc: 3\n",
	] {
		assert_eq!(told(text), [""; 0], "{text:?}");
	}
}

#[test]
fn word_and_quoted_word_are_2_keys() {
	assert_eq!(told("1: a\n\"1\": b\nyes: c\non: d\n'yes': e\n"), [""; 0]);
	assert_eq!(
		told("1: a\n1: b\n"),
		["2:1: the key `1` stands in line 1 already"]
	);
	assert_eq!(
		told("yes: a\nyes: b\n"),
		["2:1: the key `yes` stands in line 1 already"]
	);
}

#[test]
fn key_after_a_name_is_still_a_key() {
	assert_eq!(
		told("a: &a 1\nb: *a\nc: *a\nb: 2\n"),
		["4:1: the key `b` stands in line 2 already"]
	);
	assert_eq!(told("a: &a x\n*a : 1\nb: 2\n"), [""; 0]);
}

#[test]
fn long_or_odd_key_is_shortened() {
	let name = "k".repeat(300);
	assert_eq!(
		told(&format!("{name}: 1\n{name}: 2\n")),
		[format!(
			"2:1: the key `{shown}..` stands in line 1 already",
			shown = "k".repeat(60)
		)]
	);
	assert_eq!(
		told("\"a\\nb\": 1\n\"a\\nb\": 2\n"),
		["2:1: the key `a\\nb` stands in line 1 already"]
	);
}

#[test]
fn a_second_merge_key_is_told() {
	assert_eq!(
		told("a: &a {b: 1}\nc:\n  <<: *a\n  <<: *a\n  b: 2\n"),
		["4:3: the key `<<` stands in line 3 already"]
	);
	assert_eq!(told("a: &a {b: 1}\nc: {<<: [*a, *a], b: 2}\n"), [""; 0]);
	assert_eq!(told("'<<': 1\n'<<': 2\n").len(), 1);
}

#[test]
fn a_merge_key_takes_a_map_or_a_list_of_maps() {
	for text in [
		"<<: {a: 1}\n",
		"<<: []\n",
		"<<: [{a: 1}, {b: 1}]\n",
		"a: &a [{b: 1}]\nc: {<<: *a}\n",
		"a: &a {b: &b {c: 1}}\nd: {<<: [*a, *b]}\n",
		"a: &a\n  b: {<<: *a}\n",
	] {
		assert_eq!(told(text), [""; 0], "{text:?}");
	}
	for text in [
		"<<: 1\n",
		"<<: [{a: 1}, 1]\n",
		"<<: [[{a: 1}]]\n",
		"a: &a 1\n<<: *a\n",
		"a: &a [1]\n<<: *a\n",
	] {
		let told = told(text);
		assert_eq!(told.len(), 1, "{text:?}");
		assert!(told.concat().contains("takes a map or a list"), "{told:?}");
	}
}

#[test]
fn one_value_spelled_in_2_ways_is_1_key() {
	for (first, second) in [
		("true", "True"),
		("false", "FALSE"),
		("1", "0x1"),
		("8", "0o10"),
		("1", "+1"),
		("1", "1.0"),
		("3.1", "3.10"),
		("1e3", "1000"),
		("null", "~"),
		("NULL", "null"),
	] {
		assert_eq!(
			told(&format!("{first}: a\n{second}: b\n")),
			[format!("2:1: the key `{second}` stands in line 1 already")]
		);
	}
	for (first, second) in [
		("1", "'1'"),
		("true", "'true'"),
		("true", "yes"),
		("true", "1"),
		("10", "010"),
		("1.2.3", "1.2.30"),
		("0xg", "0x"),
		("nan", "inf"),
		("-1", "1"),
	] {
		assert_eq!(
			told(&format!("{first}: a\n{second}: b\n")),
			[""; 0],
			"{first} {second}"
		);
	}
}

#[test]
fn broken_text_is_an_error_and_nothing_else_is_told() {
	let error = key_fault_list("a: 1\na: 2\nb: [\n").unwrap_err();
	assert_eq!(error.line, 3, "{error}");
}

#[test]
fn a_name_used_often_costs_no_copy() {
	let mut text = "b: &b\n".to_owned();
	for number in 0_u32..1000 {
		writeln!(text, "  k{number}: 1").unwrap();
	}
	for number in 0_u32..1200 {
		writeln!(text, "u{number}:\n  <<: *b").unwrap();
	}
	assert_eq!(told(&text), [""; 0]);
}
