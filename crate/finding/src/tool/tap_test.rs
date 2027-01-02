use crate::test_support::{line_text, parse_both, parse_stdout, view};
use crate::{Parser, is_good_tap_result, is_tap_result};

fn read(text: &str) -> Vec<String> {
	view(&parse_stdout(&Parser::Tap, text.as_bytes()))
}

#[test]
fn good_runs_have_no_finding() {
	for text in [
		"1..2\nok 1 a\nok 2 - b\n",
		"TAP version 13\nok 1 - a\nok 2 - b\n1..2\n",
		"TAP version 14\n1..2\nok 2 b\nok 1 a\n",
		"1..2\nok\nok\n",
		"1..1\r\nok 1 a\r\n",
		"\u{feff}1..1\nok 1 a\n",
		"1..1\nnot ok 1 later # TODO write it\n",
		"1..1\nnot ok 1 later # todo\n",
		"1..1\nnot ok 1 later # SKIP why\n",
		"1..1\nok 1 a # SKIP no docker\n",
		"1..1\nok 1 a # Skipped: no docker\n",
		"1..1\n    1..2\n    ok 1 x\n    not ok 2 y\nok 1 a\n",
		"1..1\nok 1 a\nnot okay, only words\nokay\n1..x\n 1..9\n",
		"1..1\n# not ok 1 in a remark\nok 1 a\n",
		"1..1\nok 1 a\n  ---\n  file: a.sh\n  ...\n",
		"1..1\nok 1 100% \\# TODO is a word\n",
		"1..1\nok 1 - 2 words\n",
	] {
		assert_eq!(read(text), Vec::<String>::new(), "{text}");
	}
}

#[test]
fn reason_of_a_run_that_skipped_all_is_no_finding() {
	for (text, reason) in [
		("1..0 # skip no docker\n", Some("no docker")),
		("1..0 # SKIP\n", Some("")),
		("1..0 # Skipped: no docker\n", Some("no docker")),
		(
			"1..0 # WWW::Mechanize not installed\n",
			Some("WWW::Mechanize not installed"),
		),
		("1..1\nok 1 a # skip no docker\n", None),
		("1..0 # skip\nBail out!\n", None),
	] {
		let parsed = parse_stdout(&Parser::Tap, text.as_bytes());
		assert_eq!(parsed.skipped.as_deref(), reason, "{text}");
		assert_eq!(
			parsed.finding_list.is_empty(),
			!text.contains("Bail"),
			"{text}"
		);
	}
}

#[test]
fn run_that_did_not_end_or_told_nothing_fails() {
	for (text, told) in [
		("1..5\nok 1 a\nok 2 b\nok 3 c\n", "told 3 of 5 tests"),
		("1..1\nok 1 a\nok 2 b\n", "told 2 of 1 test"),
		("1..1\n", "told 0 of 1 test"),
		(
			"ok 1 a\nok 2 b\n",
			"told 2 tests and no plan (1..2): it may have ended early",
		),
		("1..2\nok 1 a\nok 1 a\n", "told 2 tests, but not test 2"),
		(
			"1..1\nok 99999999999999999999999 a\n",
			"told 1 test, but not test 1",
		),
		(
			"ok 1\n1..2\nok 2\n",
			"the plan 1..2 stands between the tests",
		),
		("1..1\nok 1 a\n1..1\nok 1 a\n", "told 2 plans, a run has 1"),
		("1..1\nok 1 a\nBail out! no disk\n", "bailed out: no disk"),
		("Bail out!\n", "bailed out"),
		("1..0\n", "no test"),
		("1..0 #\n", "no test"),
		("    Bail out! sub\n1..1\nok 1 a\n", "bailed out: sub"),
		("", "no test"),
	] {
		let found_list = read(text);
		assert_eq!(found_list.len(), 1, "{text}");
		assert_eq!(
			found_list[0].lines().next().unwrap(),
			format!("error  {told} [-]"),
			"{text}"
		);
	}
}

#[test]
fn words_of_a_run_without_a_test_are_kept() {
	let parsed = parse_both(
		&Parser::Tap,
		b"1..0\n",
		b"ERROR: Found no tests. (Try `--allow-empty-suite`?)\n",
	);
	assert_eq!(
		view(&parsed),
		["error  no test [-]\nERROR: Found no tests. (Try `--allow-empty-suite`?)\n1..0"]
	);
}

#[test]
fn failed_test_of_bats_has_the_place_in_the_test_file() {
	assert_eq!(
		read(concat!(
			"1..3\n",
			"not ok 1 fails (odd) # x\n",
			"# (in test file t/a b.bats, line 3)\n",
			"#   `[ \"$output\" = b ]' failed\n",
			"ok 2 skips # skip no docker\n",
			"not ok 3 in helper\n",
			"# (from function `helper' in file t/lib.bash, line 7,\n",
			"#  in test file t/a.bats, line 9)\n",
			"#   `helper' failed\n",
		)),
		[
			"error t/a b.bats:3 fails (odd) # x [-]\n(in test file t/a b.bats, line 3)\n`[ \"$output\" = b ]' failed",
			"error t/a.bats:9 in helper [-]\n(from function `helper' in file t/lib.bash, line 7,\nin test file t/a.bats, line 9)\n`helper' failed",
		]
	);
}

#[test]
fn failed_test_of_shellspec_has_its_place_and_its_name() {
	assert_eq!(
		read(concat!(
			"1..2\n",
			"ok 1 - x good\n",
			"not ok 2 - x bad # FAILED\n",
			"# (in specfile spec/a_spec.sh, line 8)\n",
			"# The output should equal 2\n",
		)),
		[
			"error spec/a_spec.sh:8 x bad [-]\n(in specfile spec/a_spec.sh, line 8)\nThe output should equal 2"
		]
	);
}

#[test]
fn warned_test_of_shellspec_has_its_name_without_the_mark() {
	assert_eq!(
		read(concat!(
			"1..1\n",
			"not ok 1 - x warned # WARNED\n",
			"# (in specfile spec/a_spec.sh, line 10, WARNED)\n",
		)),
		["error spec/a_spec.sh:10 x warned [-]\n(in specfile spec/a_spec.sh, line 10, WARNED)"]
	);
}

#[test]
fn place_is_read_in_every_form() {
	for (text, place) in [
		("#   at t/a.t line 4.\n", "t/a.t:4"),
		(
			"# (in specfile t/a_spec.sh, line 8, WARNED)\n",
			"t/a_spec.sh:8",
		),
		("  ---\n  file: 't/a.js'\n  line: 12\n  ...\n", "t/a.js:12"),
		("  ---\n  at: t/a.js:3:4\n  ...\n", "t/a.js:3:4"),
		("    at fn (t/a.js:3:4)\n", "t/a.js:3:4"),
		("# t/a.sh: line 12: nope: command not found\n", "t/a.sh:12"),
		("# see http://localhost:80/a\n", ""),
		("# at 10:30:12 it broke\n", ""),
		("# expected a:1\n", ""),
	] {
		let parsed = parse_stdout(&Parser::Tap, format!("1..1\nnot ok 1 a\n{text}").as_bytes());
		assert_eq!(parsed.finding_list.len(), 1, "{text}");
		assert_eq!(parsed.finding_list[0].place(), place, "{text}");
	}
}

#[test]
fn failed_test_without_a_name_has_its_number() {
	assert_eq!(read("1..2\nok\nnot ok\n"), ["error  test 2 failed [-]"]);
}

#[test]
fn report_on_stderr_counts_when_stdout_has_none() {
	assert_eq!(
		view(&parse_both(
			&Parser::Tap,
			b"",
			b"1..1\nnot ok 1 bats-gather-tests\n# bad syntax\n",
		)),
		["error  bats-gather-tests [-]\nbad syntax"]
	);
	assert_eq!(
		view(&parse_both(
			&Parser::Tap,
			b"1..1\nok 1 a\n",
			b"not ok 1 words of a tested program\n",
		)),
		Vec::<String>::new()
	);
}

#[test]
fn any_byte_and_many_lines_are_read() {
	let text = line_text(10_000, |line| {
		format!("not ok {number} - a\n# x\n", number = line + 1)
	});
	let parsed = parse_stdout(&Parser::Tap, text.as_bytes());

	assert!(parsed.finding_list.len() > 1);
	assert_eq!(
		view(&parse_stdout(
			&Parser::Tap,
			b"1..1\nnot ok 1 caf\xe9\x00\x1b[31m\n\xff\xfe\n"
		)),
		["error  caf\u{fffd} [-]\n\u{fffd}\u{fffd}"]
	);
}

#[test]
fn result_plan_and_version_are_lines_of_tap() {
	for line in [
		"ok 1 a",
		"    not ok 2 - b",
		"1..3",
		"TAP version 14",
		"Bail out! x",
	] {
		assert!(is_tap_result(line), "{line}");
	}
	for line in ["", "# ok 1", "okay", "error: 1 of 3", "1..x"] {
		assert!(!is_tap_result(line), "{line}");
	}
}

#[test]
fn good_line_of_tap_tells_no_failure() {
	for line in [
		"TAP version 14",
		"1..3",
		"1..0 # skip a",
		"  ok 1 a",
		"not ok 1 a # TODO b",
	] {
		assert!(is_good_tap_result(line), "{line}");
	}
	for line in ["not ok 1 a", "Bail out! x", "# a", "disk full"] {
		assert!(!is_good_tap_result(line), "{line}");
	}
}
