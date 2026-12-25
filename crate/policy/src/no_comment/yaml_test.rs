use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn yaml_refuses_a_comment() {
	assert_refused(&NoComment, "a.yml", &["# note\na: 1\n"]);
	assert_refused(
		&NoComment,
		"a.yaml",
		&[
			"a: 1 # note\n",
			"a: \"b\" # note\n",
			"a: 'it''s' # note\n",
			"a: don't # note\n",
			"a: [b, 'c # d'] # note\n",
			"a: {b: c, d: \"e\"} # note\n",
			"a: !tag \"b\" # note\n",
			"a: &anchor b # note\n",
			"a: *anchor # note\n",
			"a: [&b c, *b] # note\n",
			"a: \"open # note\n",
			"- - a # note\n",
			"? a # note\n: b\n",
			"a: b\n  c # note\n",
			"a: > b # note\n",
			"[a, \"b\":c] # note\n",
		],
	);
}

#[test]
fn yaml_accepts_a_hash_inside_a_scalar() {
	assert_accepted(
		&NoComment,
		"a.yaml",
		&[
			"a: \"b # c\"\n",
			"a: 'b # c'\n",
			"a: b#c\n",
			"a: http://x.y/z#d\n",
			"a: \"b\n  # c\"\n",
			"a: \"b \\\" # c\"\n",
			"\"a # b\": 1\n",
		],
	);
}

#[test]
fn yaml_accepts_a_hash_inside_a_block_scalar() {
	assert_accepted(
		&NoComment,
		"a.yaml",
		&[
			"run: |\n  echo hi # there\n  # more\nnext: 1\n",
			"run: >-\n\n  # text\n\n  # more\n",
			"- |\n  # text\n- b\n",
			"- run: |\n    # text\n  next: 1\n",
			"a:\n  - |2+\n     # text\n    # more\n",
			"a:\n  |\n  # text\n",
			"a: !!str |\n  # text\n",
			"--- |\n# text\n",
			"\"a\": |\n  # text\n",
			"\"a\n  b\": |\n  # text\n",
		],
	);
}

#[test]
fn yaml_finds_a_comment_around_a_block_scalar() {
	assert_eq!(
		report(
			&NoComment,
			"a.yaml",
			"a: | # note\n  # text\n# note\nb: 1\n"
		),
		["1:6: comment", "3:1: comment"]
	);
	assert_eq!(
		report(&NoComment, "a.yaml", "a:\n  b: |\n      text\n    # note\n"),
		["4:5: comment"]
	);
	assert_eq!(
		report(&NoComment, "a.yaml", "a: |\n# note\nb: 1\n"),
		["2:1: comment"]
	);
	assert_eq!(
		report(&NoComment, "a.yaml", "--- |\n# text\n--- # note\na: 1\n"),
		["3:5: comment"]
	);
	assert_eq!(
		report(&NoComment, "a.yaml", "a: |#\n  # note\n"),
		["2:3: comment"]
	);
}

#[test]
fn yaml_does_not_open_a_block_scalar_in_a_flow_collection() {
	assert_eq!(
		report(&NoComment, "a.yaml", "a: [|\n  # note\n]\n"),
		["2:3: comment"]
	);
}

#[test]
fn yaml_reads_a_quote_inside_a_plain_scalar_of_several_lines_as_text() {
	assert_eq!(
		report(&NoComment, "a.yaml", "a: it is\n  'twas # note\nb: 'c'\n"),
		["2:9: comment"]
	);
	assert_eq!(
		report(&NoComment, "a.yaml", "- a\n\n  \"b # note\n- \"c\"\n"),
		["3:6: comment"]
	);
	assert_accepted(
		&NoComment,
		"a.yaml",
		&[
			"a: b\nc: 'd # e'\n",
			"- a\n- 'b # c'\n",
			"a:\n  'b # c'\n",
			"a: &b\n  'c # d'\n",
		],
	);
}
