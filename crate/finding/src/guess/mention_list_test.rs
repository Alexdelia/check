use crate::test_support::{guessed_in, line_text};

const PATH_LIST: &[&str] = &["src/a.rs", "src/b.rs", "tests/test_a.py"];

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, text)
}

#[test]
fn every_failed_test_of_a_file_is_told() {
	assert_eq!(
		read(concat!(
			"FAILED tests/test_a.py::test_one - assert 1 == 2\n",
			"FAILED tests/test_a.py::test_two\n",
			"FAILED tests/test_a.py::test_three - assert 3 == 4\n",
		)),
		[
			"error tests/test_a.py test_one - assert 1 == 2 [-]\ntest_two\ntest_three - assert 3 == 4"
		]
	);
	let many = line_text(9, |number| {
		format!("FAILED tests/test_a.py::test_{number}\n")
	});
	assert_eq!(read(&many).last().unwrap(), "+2 more in the log");
}

#[test]
fn error_of_a_file_is_told_beside_a_placed_warning_in_any_order() {
	let file_error = "error: src/a.rs: cannot parse the header of this file\n";
	let placed = "src/a.rs:5:1: warning: odd thing here\n";
	for text in [
		format!("{file_error}{placed}"),
		format!("{placed}{file_error}"),
	] {
		assert_eq!(
			read(&text),
			[
				"warning src/a.rs:5:1 odd thing here [-]",
				"error src/a.rs cannot parse the header of this file [-]",
			]
		);
	}
	assert_eq!(
		read("src/a.rs: FAILED\nsrc/a.rs:5:1: note: see the docs here\n"),
		[
			"info src/a.rs:5:1 see the docs here [-]",
			"error src/a.rs FAILED [-]",
		]
	);
}

#[test]
fn mention_that_repeats_a_finding_is_not_told_twice() {
	for more in [
		"error: src/a.rs: odd thing here\n",
		"2 errors in src/a.rs\n",
		"src/a.rs: odd thing here\n",
	] {
		assert_eq!(
			read(&format!("src/a.rs:5:1: error: odd thing here\n{more}")),
			["error src/a.rs:5:1 odd thing here [-]"],
			"{more}"
		);
	}
}

#[test]
fn bad_line_wins_over_a_harmless_one_of_the_same_file() {
	assert_eq!(
		read("looked at src/a.rs\nerror: src/a.rs: cannot parse it\n"),
		["error src/a.rs cannot parse it [-]"]
	);
}

#[test]
fn place_in_a_summary_counts_when_nobody_told_it() {
	assert_eq!(
		read("src/a.rs:5:1: error: odd thing here\n1 error: src/a.rs:9 is odd\n"),
		[
			"error src/a.rs:5:1 odd thing here [-]",
			"+1 more in the log"
		]
	);
}

#[test]
fn line_of_another_file_is_not_given_to_the_first_one() {
	assert_eq!(
		read("2 errors: src/b.rs is broken by src/a.rs:9\n"),
		["error src/b.rs 2 errors: src/b.rs is broken by src/a.rs:9 [-]"]
	);
}
