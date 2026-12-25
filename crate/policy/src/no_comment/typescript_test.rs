use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn typescript_refuses_every_comment_form() {
	assert_refused(
		&NoComment,
		"a.ts",
		&[
			"const x = 1; // note\n",
			"/** documents the item */\n",
			"// biome-ignore lint/suspicious/noExplicitAny: x\n",
			"// @ts-expect-error\n",
			"// deno-coverage-ignore\n",
			"foo(/* note */ x);\n",
			"x;// note\n",
		],
	);
}

#[test]
fn typescript_finds_a_comment_after_a_string() {
	assert_refused(
		&NoComment,
		"a.ts",
		&[
			"const s = `a`; // note\n",
			"const s = `a // b`; // note\n",
			"const s = `a` + `b`; /* note */\n",
			"const s = `a ${\"`\"} b`; // note\n",
			"const s = `a ${ {b: `}`} } c`; // note\n",
			"const s = `a ${ b /* note */ } c`;\n",
			"const s = 'it\\'s'; // note\n",
		],
	);
}

#[test]
fn typescript_finds_a_comment_after_a_regex_literal() {
	assert_refused(
		&NoComment,
		"a.ts",
		&[
			"const f = (s: string): boolean => /\"/.test(s); // note\n",
			"const quote = /\"/; // note\n",
			"const quote = /'/g; // note\n",
			"const slash = /[/\"]/; // note\n",
			"function f() { return /`/ } // note\n",
		],
	);
}

#[test]
fn typescript_reads_a_slash_after_an_operand_as_a_division() {
	assert_refused(
		&NoComment,
		"a.ts",
		&[
			"const x = a / 2; // note / b\n",
			"const x = (a) / 2; // note / b\n",
			"const x = a[0] / 2; // note / b\n",
			"const x = i++ / 2; // note / b\n",
			"const x = a! / 2; // note / b\n",
			"const x = a.in / 2; // note / b\n",
		],
	);
	assert_accepted(
		&NoComment,
		"a.ts",
		&[
			"const half = total / 2;\n",
			"= / 2",
			"const half = total / 2; const glob = \"src/**/*.ts\";\n",
			"const half = a.of / 2; const glob = \"/*\";\n",
		],
	);
}

#[test]
fn typescript_accepts_a_comment_opening_inside_a_literal() {
	assert_accepted(
		&NoComment,
		"a.ts",
		&[
			"const s = `a // b`;\n",
			"const s = `a\\` // b`;\n",
			"const url = `http://${host}/x`;\n",
			"const s = \"a // b\"; // TODO: x\n",
			"const quote = /\"/g;\n",
			"const slash = /\\/\\//;\n",
			"const s = `a ${\"`\"} b`;\n",
			"const s = \"`\"; const t = \"//\";\n",
			"const x = 1;\n",
			"const s = \"a \\\n// b\";\n",
		],
	);
}

#[test]
fn typescript_accepts_what_the_line_based_script_misread() {
	assert_accepted(
		&NoComment,
		"a.ts",
		&[
			"const s = `a\n// b\n/* c */`;\n",
			"const either = /[ //]/;\n",
			"if (x) {}\n/\"/.test(y);\n",
		],
	);
}

#[test]
fn typescript_does_not_let_an_unclosed_literal_hide_a_comment() {
	assert_refused(
		&NoComment,
		"a.ts",
		&["don't // note\n", "x = / 2;\n// note\n", "= /a\\\n// b\n"],
	);
}

#[test]
fn typescript_skips_a_script_shebang() {
	assert_accepted(
		&NoComment,
		"a.ts",
		&["#!/usr/bin/env -S deno run //\nconst x = 1;\n"],
	);
}

#[test]
fn markup_refuses_a_comment_in_code_and_in_a_tag() {
	assert_refused(
		&NoComment,
		"a.tsx",
		&[
			"const x = 1; /* note */\n",
			"const a = <p>{/* note */}</p>;\n",
			"{/* biome-ignore lint/a11y/useAltText: x */}\n",
			"const a = <p /* note */ id=\"b\">x</p>;\n",
			"const a = <p>don't</p>; // note\n",
			"const a = <p>don't {/* it's */} won't</p>;\n",
			"const a = <><b.c d={e} /></>; // note\n",
			"const a = <F<string> b=\"c\">it's</F>; // note\n",
			"const a = x < y; // note\n",
		],
	);
}

#[test]
fn markup_accepts_a_comment_opening_in_element_text() {
	assert_accepted(
		&NoComment,
		"a.tsx",
		&[
			"const s = `a /* b */`;\n",
			"const a = <a href=\"https://x.y/z\">x</a>;\n",
			"const a = <a>see https://x.y/z</a>;\n",
			"const a = <a><b>/* c */</b> // d</a>;\n",
			"const a = c && <a b=\"x\n// y\">z</a>;\n",
			"const f = () => { return <a>//</a>; };\n",
			"for (const x of <a>//</a>) {}\n",
		],
	);
}

#[test]
fn markup_never_reads_a_type_parameter_as_an_element() {
	assert_refused(
		&NoComment,
		"a.tsx",
		&[
			"const f = <T,>(x: T) => x; // note\n",
			"const f = <T extends U>(x: T) => x; // note\n",
			"const f = <const T,>(x: T) => x; // note\n",
			"const f = <T = U,>(x: T) => x; // note\n",
			"type F = <T>(x: T) => T; // note\n",
			"const x: Array<string> = []; // note\n",
		],
	);
	assert_eq!(
		report(&NoComment, "a.tsx", "type F = <T>(x: T) => T;\n// note\n"),
		["2:1: comment"]
	);
}

#[test]
fn typescript_reads_a_slash_after_a_condition_as_a_regex_literal() {
	assert_refused(
		&NoComment,
		"a.ts",
		&[
			"if (a) /\"/.test(b); // it is \"c\"\n",
			"while ((a)) /'/.exec(b); // it is 'c'\n",
		],
	);
	assert_refused(
		&NoComment,
		"a.ts",
		&[
			"const x = f(a) / 2; // note / b\n",
			"const x = a.if(b) / 2; // note / b\n",
		],
	);
}

#[test]
fn typescript_never_reads_the_opening_of_a_comment_as_the_end_of_a_regex_literal() {
	assert_refused(
		&NoComment,
		"a.ts",
		&[
			"const x = {}\n/ 2; // note\n",
			"const x = {} / 2; // note\n",
			"const x = {} / 2; /* note */\n",
			"const x = of / 2; // note\n",
			"const x = this.#in / 2; // note / b\n",
			"f(({}) / 2; // note / b\n",
		],
	);
	assert_accepted(&NoComment, "a.ts", &["for (const x of /[ //]/g) {}\n"]);
}

#[test]
fn typescript_leaves_an_unclosed_parenthesis_at_the_end_of_its_block() {
	assert_refused(&NoComment, "a.ts", &["const s = `${f(a}`; // it is `b`\n"]);
}
