use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn python_refuses_a_comment() {
	assert_refused(
		&NoComment,
		"a.py",
		&[
			"x = 1  # note\n",
			"x = 1# note\n",
			"x = 1  # TODO: x # noqa: E501\n",
			"# TODO: x # pragma: no cover\n",
			"x = 1  # TODO: x#noqa: E501\n",
			"# TODO: x#pragma: no cover\n",
			"x = 1  # TODO: https://x.y/z#noqa: F401\n",
			"# TODO: see https://x.y/z#pragma: no cover\n",
			"#!this is a comment\nx = 1\n",
			"x = \"\"\"\na\n\"\"\"\ny = 2  # note\n",
			"f(\n\tx,  # note\n)\n",
			"x = 'a' # note\n",
			"x = r'\\' # b' # note\n",
			"x = 'open # note\n",
		],
	);
	assert_refused(&NoComment, "a.py", &[b"x\xff # note\n"]);
}

#[test]
fn python_refuses_a_docstring() {
	assert_refused(
		&NoComment,
		"a.py",
		&[
			"\"\"\"Module doc.\"\"\"\nx = 1\n",
			"def f():\n\t\"\"\"Doc.\n\n\tmore\n\t\"\"\"\n\treturn 1\n",
			"def f():\n\t'doc'\n\treturn 1\n",
			"class A:\n\tr'''raw'''\n",
			"x = 1\n\"\"\"attribute doc\"\"\"\n",
			"def f():\n\t\"\"\"a\"\"\"  # note\n",
			"f(  # TODO: later\n\tx,\n)\n\"\"\"doc\"\"\"\n",
			"def f():\r\n\t\"\"\"Doc.\"\"\"\r\n\treturn 1\r\n",
			"x = 1\r\n\"\"\"a\r\nb\"\"\"\r\n",
			"def f():  # TODO: x \\\n\t\"\"\"doc\"\"\"\n",
			"\"doc\"",
			"x = 1; \"doc\"\n",
			"\x0c\n\x0c\"doc\"\n",
		],
	);
}

#[test]
fn python_refuses_a_docstring_the_line_based_script_missed() {
	assert_eq!(
		report(&NoComment, "a.py", "def f() -> int: \"doc\"\n"),
		["1:17: docstring"]
	);
	assert_eq!(
		report(&NoComment, "a.py", "class A: \"doc\"\n"),
		["1:10: docstring"]
	);
	assert_eq!(
		report(&NoComment, "a.py", "async def f(): \"doc\"\n"),
		["1:16: docstring"]
	);
	assert_eq!(
		report(&NoComment, "a.py", "\"a\" \\\n\t\"b\"\n"),
		["1:1: docstring"]
	);
	assert_eq!(
		report(&NoComment, "a.py", "f\"a { b }\"\n"),
		["1:1: docstring"]
	);
}

#[test]
fn python_reports_a_docstring_once_before_a_later_comment() {
	assert_eq!(
		report(&NoComment, "a.py", "x = 1\n\"\"\"doc\nmore\"\"\" # note\n"),
		["2:1: docstring", "3:9: comment"]
	);
}

#[test]
fn python_accepts_a_hash_or_a_string_that_is_a_value() {
	assert_accepted(
		&NoComment,
		"a.py",
		&[
			"x = \"a # b\"\n",
			"x = \"a # b\"  # TODO: x\n",
			"x = 1  # FIXME: later\n",
			"x = 1  # TODO: see #12\n",
			"x = \"\"\"\n# heading\nkey:\n\"\"\"\n",
			"f(\n\t\"\"\"\n\tSELECT 1 # no\n\t\"\"\",\n)\n",
			"f(  # TODO: later\n\t\"\"\"\n\ttext\n\t\"\"\",\n)\n",
			"f(\n\t\"a\",\n\t\"b\",\n)\n",
			"x = 'a\\' # b'\n",
			"x = 1 + \\\n\t\"a\"\n",
			"x = \"\"\"\r\na\r\n\"\"\"\r\n",
			"x = 1 + \\\r\n\t\"a\"\r\n",
			"x = 'a \\\r\n# b'\r\n",
			"x: \"Type\"\n",
			"x = lambda: \"a\"\n",
			"x = {\n\t\"a\": \"b\",\n}\n",
			"f(\"a\")\n",
			"if x: f(\"a\")\n",
			"x\"a\"\n",
		],
	);
}

#[test]
fn python_reads_a_hash_in_an_interpolated_string() {
	assert_accepted(
		&NoComment,
		"a.py",
		&[
			"x = f\"{y[\"a\"]}\"\n",
			"x = f\"{y.z:#x}\"\n",
			"x = f\"{y!r:#{width}}\"\n",
			"x = f\"{{ # {y} # }}\"\n",
			"x = f\"\\N{DASH} # {y}\"\n",
			"x = f\"\\{y} # \\\" #\"\n",
			"x = f\"\"\"{y}\n# a \" b\n\"\"\"\n",
			"x = rf'{y}\\d # a'\n",
			"x = t\"{y} # a\"\n",
		],
	);
	assert_refused(
		&NoComment,
		"a.py",
		&[
			"x = f\"{y[\"a\"]}\" # note\n",
			"x = f\"{y:>{width}}\" # note\n",
			"x = f\"{\n\ty # note\n}\"\n",
			"x = f\"{f'{y}'}\" # note\n",
			"x = rf\"\\N{y}\" # note\n",
			"x = f\"open\ny = 1 # note\n",
		],
	);
}

#[test]
fn python_accepts_an_absolute_shebang() {
	assert_accepted(&NoComment, "a.py", &["#!/usr/bin/env python3\nx = 1\n"]);
}
