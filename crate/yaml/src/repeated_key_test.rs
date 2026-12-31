use crate::repeated_key_list;

fn told(text: &str) -> Vec<String> {
	repeated_key_list(text)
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
fn merge_word_may_repeat() {
	assert_eq!(
		told("a: &a {b: 1}\nc:\n  <<: *a\n  <<: *a\n  b: 2\n"),
		[""; 0]
	);
	assert_eq!(told("'<<': 1\n'<<': 2\n").len(), 1);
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
fn what_stands_before_broken_text_is_told() {
	assert_eq!(told("a: 1\na: 2\nb: [\n").len(), 1);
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
