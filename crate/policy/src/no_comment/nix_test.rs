use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn nix_refuses_every_comment_form() {
	assert_refused(
		&NoComment,
		"a.nix",
		&[
			"a = 1; # note\n",
			"a = 1; /* note */\n",
			"# note\nx = 1;\n",
			"x = f (/* x */ a);\n",
			"a = 1;#note\n",
			"a = b/* note */;\n",
		],
	);
}

#[test]
fn nix_finds_a_comment_after_a_string_or_in_an_interpolation() {
	assert_refused(
		&NoComment,
		"a.nix",
		&[
			"a = \"b\"; # note\n",
			"a = \"b \\\" c\"; # note\n",
			"a = \"${\"b\"}\"; # note\n",
			"a = \"$${b}\"; # note\n",
			"a = \"$\"; # note\n",
			"a = \"$\\\"\"; # note\n",
			"a = ''b''; # note\n",
			"a = ''b ''' c''; # note\n",
			"a = ''b ''${ c''; # note\n",
			"a = ''b ''\\n c''; # note\n",
			"a = ''b $''; # note\n",
			"a = ''$${b}''; # note\n",
			"a = ''${ {b = 1;}.b # note\n}'';\n",
			"foldl' f; b = foldl' g; # note\n",
		],
	);
}

#[test]
fn nix_accepts_a_comment_opening_inside_a_string() {
	assert_accepted(
		&NoComment,
		"a.nix",
		&[
			"a = \"${x}#y\";\n",
			"a = \"${b}\";\n",
			"x = 1;\n",
			"a = \"b # c /* d */\";\n",
			"x = ''\n  cp --recursive ${src}/* $out/\n  rm -rf $out/*\n'';\n",
			"a = b // c;\n",
			"a = ./b/c;\n",
			"foldl'' = f'' x'';\n",
		],
	);
}

#[test]
fn nix_accepts_a_shell_comment_inside_an_indented_string() {
	assert_accepted(
		&NoComment,
		"a.nix",
		&[
			"x = ''\n  # shell\n  echo hi # there\n'';\n",
			"x = \"\n# text\n\";\n",
		],
	);
}

#[test]
fn nix_does_not_nest_a_block_comment() {
	assert_eq!(
		report(&NoComment, "a.nix", "/* a /* b */ x = 1; # c\n"),
		["1:1: comment", "1:21: comment"]
	);
}

#[test]
fn nix_accepts_a_shebang_on_the_first_line_only() {
	assert_accepted(&NoComment, "a.nix", &["#!/usr/bin/env nix-shell\nx\n"]);
	assert_eq!(
		report(
			&NoComment,
			"a.nix",
			"#!/usr/bin/env nix-shell\n#!nix-shell -i bash\nx\n"
		),
		["2:1: comment"]
	);
}
