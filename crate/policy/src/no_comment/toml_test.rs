use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn toml_refuses_a_comment() {
	assert_refused(
		&NoComment,
		"a.toml",
		&[
			"a = \"b\" # note\n",
			"# note\na = 1\n",
			"a = 1# note\n",
			"a = 'b\\' # note\n",
			"a = \"b \\\" c\" # note\n",
			"a = \"\"\"\nb\n\"\"\" # note\n",
			"a = \"\"\"b\"\"\"\"\" # note\n",
			"a = \"\"\"b \\\"\"\"\" # note\n",
			"a = '''b''''' # note\n",
			"a = \"open # note\n",
		],
	);
}

#[test]
fn toml_accepts_a_hash_inside_a_string() {
	assert_accepted(
		&NoComment,
		"a.toml",
		&[
			"a = \"b # c\"\n",
			"a = 'b # c'\n",
			"a = \"\"\"\n# b\n\"\" # c\n\"\"\"\n",
			"a = '''\n# b\n\\'''\n",
			"\"a#b\" = 1\n",
		],
	);
}

#[test]
fn toml_accepts_the_line_that_names_its_schema() {
	assert_accepted(
		&NoComment,
		"a.toml",
		&["#:schema https://a.example/b.json\na = 1\n"],
	);
	assert_refused(
		&NoComment,
		"a.toml",
		&["#:note\n", "a = 1 #:schema b.json\n", "#:schemas b\n"],
	);
}

#[test]
fn toml_does_not_let_an_unclosed_literal_hide_the_next_line() {
	assert_eq!(
		report(&NoComment, "a.toml", "a = 'open\n# note\nb = 'c'\n"),
		["2:1: comment"]
	);
}
