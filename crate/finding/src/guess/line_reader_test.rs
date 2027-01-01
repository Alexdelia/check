use crate::test_support::{guess_in, guessed_in, line_text};

const PATH_LIST: &[&str] = &[
	"app/main.py",
	"one/util.py",
	"src/a.rs",
	"src/lib.rs",
	"test/a.test.js",
];

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, text)
}

#[test]
fn quoted_code_holds_no_place() {
	assert_eq!(
		read(concat!(
			"error[E0308]: mismatched types\n",
			" --> src/a.rs:3:4\n",
			"  |\n",
			"3 | let a = \"src/lib.rs:9:9\";\n",
			"  |         ^^^^ expected\n",
		)),
		["error src/a.rs:3:4 mismatched types [E0308]"]
	);
}

#[test]
fn trace_is_one_finding_at_the_nearest_place_of_the_project() {
	assert_eq!(
		read(concat!(
			"Traceback (most recent call last):\n",
			"  File \"/repo/one/util.py\", line 9, in <module>\n",
			"    main()\n",
			"  File \"/repo/app/main.py\", line 3, in main\n",
			"    load()\n",
			"  File \"/usr/lib/python3/json.py\", line 9, in load\n",
			"    x\n",
			"ValueError: bad value\n",
		)),
		["error app/main.py:3 ValueError: bad value [-]\nfrom one/util.py:9"]
	);
	assert_eq!(
		read(concat!(
			"TypeError: x is odd\n",
			"    at two (/repo/node_modules/x.js:1:1)\n",
			"    at one (/repo/test/a.test.js:3:4)\n",
		)),
		["error test/a.test.js:3:4 TypeError: x is odd [-]"]
	);
	let deep = format!(
		"RangeError: too deep\n{frame_list}",
		frame_list = line_text(200, |line| format!(
			"    at one (/repo/test/a.test.js:{line}:4)\n"
		))
	);
	assert_eq!(guess_in(PATH_LIST, "/repo", &deep).len(), 1);
}

#[test]
fn path_alone_leads_the_places_below_it() {
	assert_eq!(
		read(concat!(
			"src/a.rs\n",
			"  3:4  error  Unexpected thing  no-thing\n",
			"  5:1  warning  Odd thing  no-odd\n",
			"\n",
			"  7:1  error  after the block  no-block\n",
		)),
		[
			"error src/a.rs:3:4 Unexpected thing [no-thing]",
			"warning src/a.rs:5:1 Odd thing [no-odd]",
			"and the output",
		]
	);
}

#[test]
fn colour_between_path_and_line_is_no_hindrance() {
	assert_eq!(
		read(
			"\x1b[1msrc/a.rs\x1b[0m:\x1b[33m3\x1b[0m:\x1b[33m4\x1b[0m: \x1b[31merror\x1b[0m: odd\n"
		),
		["error src/a.rs:3:4 odd [-]"]
	);
}

#[test]
fn note_belongs_to_the_finding_above_it() {
	assert_eq!(
		read("src/a.rs:3: error: bad\nsrc/lib.rs:4: note: defined here\n"),
		["error src/a.rs:3 bad [-]\nsrc/lib.rs:4: defined here"]
	);
}

#[test]
fn severity_may_stand_before_the_path() {
	assert_eq!(
		read("warning: src/a.rs:3:4: odd thing here\nERROR src/lib.rs:5 bad thing here\n"),
		[
			"warning src/a.rs:3:4 odd thing here [-]",
			"error src/lib.rs:5 bad thing here [-]",
		]
	);
}

#[test]
fn message_may_stand_below_the_place() {
	assert_eq!(
		read(concat!(
			"thread 'main' (12) panicked at src/a.rs:3:4:\n",
			"index out of bounds\n",
			"note: run with `RUST_BACKTRACE=1`\n",
		)),
		["error src/a.rs:3:4 thread 'main' (12) panicked: index out of bounds [-]"]
	);
}

#[test]
fn number_that_goes_on_is_no_line() {
	assert_eq!(
		read("failed src/a.rs:3rd time\nsrc/lib.rs:12:30:05 broken clock here\n"),
		[
			"error src/a.rs 3rd time [-]",
			"error src/lib.rs 12:30:05 broken clock here [-]",
		]
	);
}
