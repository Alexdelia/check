use crate::Finding;
use crate::test_support::{guess_in, guessed_in, line_text};

const PATH_LIST: &[&str] = &[
	"Makefile",
	"app/main.py",
	"lib/main.dart",
	"one/util.py",
	"src/a.rs",
	"src/lib.rs",
	"test/a.test.js",
	"two/util.py",
	"x.sh",
];

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, text)
}

#[test]
fn every_form_of_an_output_is_read() {
	for (text, expected) in [
		(
			"::error file=src/a.rs,line=3::bad\nsrc/lib.rs:4: error: other\n",
			vec!["error src/a.rs:3 bad [-]", "error src/lib.rs:4 other [-]"],
		),
		(
			"::error file=gone.rs,line=3::gone\nsrc/lib.rs:4: error: other\n",
			vec!["error src/lib.rs:4 other [-]", "+1 more in the log"],
		),
		(
			"not ok 1 - adds\n# at test/a.test.js:3:4\nsrc/lib.rs:4: error: other\n",
			vec![
				"error test/a.test.js:3:4 adds [-]\nat test/a.test.js:3:4",
				"error src/lib.rs:4 other [-]",
			],
		),
		(
			"src/lib.rs:4: error: other\n{\"file\":\"src/a.rs\",\"line\":3,\"message\":\"bad\"}\n",
			vec!["error src/a.rs:3 bad [-]", "error src/lib.rs:4 other [-]"],
		),
	] {
		assert_eq!(read(text), expected, "{text}");
	}
}

#[test]
fn text_beside_the_project_is_no_finding() {
	for text in [
		"started 12:30:05\n",
		"server at localhost:8080\n1.2.3:4 no\n",
		"https://repo/src/a.rs:3:4 failed\n",
		"http://host:8080/src/a.rs:3 failed\nfetch https://host/src/a.rs:3:4\n",
		"util.py:3: error: which one\n",
		"/usr/lib/python3/site-packages/util.py:3: error: installed\n",
		"/other/src/a.rs:3: error: other project\n",
		"C:\\repo\\src\\a.rs(3,4): error CS1: odd\n",
		"error: could not find `x` in config /repo/Makefile\n",
		"INFO 12:00:01 src/a.rs: 3 passed\n",
		"",
	] {
		assert_eq!(read(text), Vec::<String>::new(), "{text}");
	}
}

#[test]
fn path_without_a_line_counts_when_nothing_better_is_there() {
	assert_eq!(
		read("Checking src/a.rs\nChecking src/lib.rs\nerror: src/lib.rs would be reformatted\n"),
		["error src/lib.rs would be reformatted [-]"]
	);
}

#[test]
fn path_is_read_from_the_folder_the_tool_ran_in() {
	for text in [
		"main.py:3: error: here\n",
		"./main.py:3: error: here\n",
		"../app/main.py:3: error: here\n",
		"/repo/app/main.py:3: error: here\n",
		"file:///repo/app/main.py:3: error: here\n",
	] {
		assert_eq!(
			guess_in(PATH_LIST, "/repo/app", text),
			[Finding {
				is_guess: true,
				..Finding::error("here").at("app/main.py").line(3)
			}],
			"{text}"
		);
	}
}

#[test]
fn name_with_any_character_is_found() {
	for path in [
		"my dir/b (1).py",
		"src/\u{fc}ber.c",
		"a:b.c",
		"web/[id].tsx",
		"it's.py",
	] {
		assert_eq!(
			guessed_in(&[path, "other"], &format!("{path}:3:4: error: bad thing\n")),
			[format!("error {path}:3:4 bad thing [-]")]
		);
	}
}

#[test]
fn finding_the_guess_cannot_place_is_counted() {
	assert_eq!(
		read("src/a.rs:3: error: one\ngone.c:3: error: gone\nbroken src/lib.rs\n"),
		[
			"error src/a.rs:3 one [-]",
			"error src/lib.rs broken [-]",
			"+1 more in the log",
		]
	);
	assert_eq!(
		read(concat!(
			"{\"file\":\"src/a.rs\",\"line\":3,\"message\":\"bad\"}\n",
			"{\"file\":\"gone.rs\",\"line\":3,\"message\":\"bad\"}\n",
		)),
		["error src/a.rs:3 bad [-]", "+1 more in the log"]
	);
}

#[test]
fn tap_tells_only_what_failed() {
	assert_eq!(
		read(concat!(
			"TAP version 13\n",
			"not ok 1 - adds\n",
			"  ---\n",
			"  at: test/a.test.js:3:4\n",
			"  ...\n",
			"ok 2 - test/a.test.js:9:9\n",
			"not ok 3 - later # TODO\n",
			"# test/a.test.js:8:8\n",
			"not ok 4 - no place\n",
			"1..4\n",
		)),
		[
			"error test/a.test.js:3:4 adds [-]\nat: test/a.test.js:3:4",
			"+1 more in the log",
		]
	);
}

#[test]
fn tap_of_bats_tells_the_line_of_the_test_file() {
	assert_eq!(
		read(concat!(
			"1..1\n",
			"not ok 1 adds\n",
			"# (from function `add' in file src/a.rs, line 7,\n",
			"#  in test file test/a.test.js, line 9)\n",
			"#   `add' failed\n",
		))[0]
			.lines()
			.next(),
		Some("error test/a.test.js:9 adds [-]")
	);
}

#[test]
fn tap_of_shellspec_tells_the_line_of_the_test_file() {
	assert_eq!(
		read(concat!(
			"1..1\n",
			"not ok 1 - adds # FAILED\n",
			"# expected src/a.rs:3 to be there\n",
			"# (in specfile test/a.test.js, line 8)\n",
		))[0]
			.lines()
			.next(),
		Some("error test/a.test.js:8 adds [-]")
	);
}

#[test]
fn number_of_findings_has_a_limit() {
	let text = line_text(1200, |line| format!("src/a.rs:{line}: error: odd\n"));
	let told_list = read(&text);
	assert_eq!(told_list.len(), 1001);
	assert_eq!(told_list.last().unwrap(), "+200 more in the log");
}

#[test]
fn long_output_is_searched_at_both_ends() {
	let filler = format!("{line}\n", line = "x".repeat(1 << 20));
	let text = format!("{filler}src/a.rs:3: error: middle\n{filler}src/a.rs:4: error: late\n");
	assert_eq!(
		read(&text),
		[
			"error src/a.rs:4 late [-]",
			"only a part of the output was searched, all of it is in the log"
		]
	);
}

#[test]
fn hostile_output_ends_and_holds_no_control_character() {
	let long = "src/a.rs ".repeat(1_000);
	let nested = "{\"a\":[".repeat(1_000);
	let broken = "{\"file\":\n".repeat(150);
	for text in [long, nested, broken] {
		assert!(guess_in(PATH_LIST, "/repo", &text).len() <= 2);
	}
	for finding in guess_in(
		PATH_LIST,
		"/repo",
		concat!(
			"src/a.rs:3: error: \x1b]0;title\x07bad\u{8}\u{9b}31m thing\n",
			"{\"file\":\"src/a.rs\",\"line\":4,\"message\":\"a\\u001b[2Jb\",\"code\":\"\\u0007E1\"}\n",
		),
	) {
		let shown = format!("{finding:?}");
		assert!(!finding.message.contains(char::is_control), "{shown}");
		assert!(
			!finding.code.unwrap_or_default().contains(char::is_control),
			"{shown}"
		);
	}
}

#[test]
fn long_list_of_documents_ends_at_the_limit() {
	let text = line_text(1200, |line| {
		format!("{{\"file\":\"src/a.rs\",\"line\":{line},\"message\":\"odd\"}}\n")
	});
	let told_list = read(&text);
	assert_eq!(told_list.len(), 1001);
	assert_eq!(
		told_list.last().unwrap(),
		"only a part of the output was searched, all of it is in the log"
	);
}

#[test]
fn path_in_another_spelling_is_the_same_file() {
	assert_eq!(
		read("../repo/src/a.rs:3: error: above\n"),
		["error src/a.rs:3 above [-]"]
	);
	assert_eq!(
		read("package:app/main.dart:5:6: bad thing here\n"),
		["error lib/main.dart:5:6 bad thing here [-]"]
	);
}
