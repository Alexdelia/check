use crate::test_support::guessed_in;

const PATH_LIST: &[&str] = &["src/a.rs", "src/b.rs"];
const OTHER: &str = "src/b.rs:5:1: error: other thing here\n";
const OTHER_TOLD: &str = "error src/b.rs:5:1 other thing here [-]";

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, &format!("{text}{OTHER}"))
}

#[test]
fn words_behind_a_place_hide_nothing() {
	for (text, told) in [
		(
			"src/a.rs:3:6: note: Check exit code directly with e.g. 'if ! mycmd;' [SC2181]\n",
			"info src/a.rs:3:6 Check exit code directly with e.g. 'if ! mycmd;' [SC2181]",
		),
		(
			"src/a.rs:3:4: width of 100% is redundant here\n",
			"error src/a.rs:3:4 width of 100% is redundant here [-]",
		),
		(
			"src/a.rs:3:1: test passes None to a parameter ... done\n",
			"error src/a.rs:3:1 test passes None to a parameter ... done [-]",
		),
		(
			"src/a.rs:3:5: error: bad thing here\n    ^~~~\n",
			"error src/a.rs:3:5 bad thing here [-]",
		),
		(
			"| src/a.rs:3 | error: bad name here |\n",
			"error src/a.rs:3 bad name here [-]",
		),
		(
			"ok\n    src/a.rs:3:1: error: swallowed thing here\n",
			"error src/a.rs:3:1 swallowed thing here [-]",
		),
		(
			"script failed with exit code 3 at src/a.rs:12\n",
			"error src/a.rs:12 script failed with exit code 3 at [-]",
		),
		(
			"src/a.rs\n  3:4  error  Check exit code directly  no-status\n",
			"error src/a.rs:3:4 Check exit code directly [no-status]",
		),
	] {
		assert_eq!(read(text), [told, OTHER_TOLD], "{text}");
	}
	assert_eq!(
		read("hint: src/a.rs:3:1: odd style of this call\n"),
		["info src/a.rs:3:1 odd style of this call [-]", OTHER_TOLD]
	);
}

#[test]
fn place_of_a_log_line_is_counted() {
	assert_eq!(
		read("INFO: src/a.rs:3:1: prefer the other form here\n"),
		[OTHER_TOLD, "+1 more in the log"]
	);
}

#[test]
fn place_of_a_passed_item_is_not_counted() {
	assert_eq!(read("ok src/a.rs:3 passed\nsrc/a.rs:4: ok\n"), [OTHER_TOLD]);
}
