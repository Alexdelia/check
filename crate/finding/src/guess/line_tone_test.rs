use crate::guess::line_tone::{is_bad, is_chatter, is_fine_place, is_progress};

#[test]
fn line_sounds_bad_by_its_words_and_not_by_a_count_of_nothing() {
	for text in [
		"would reformat",
		"Requires formatting",
		"cannot reach the database",
		"Diff in",
		"0 errors, but it is broken",
	] {
		assert!(is_bad(text), "{text}");
	}
	for text in [
		"No issues detected!",
		"0 errors",
		"errors: 0",
		"2 0 100%",
		"host db",
	] {
		assert!(!is_bad(text), "{text}");
	}
}

#[test]
fn summary_tells_nothing_new() {
	for line in [
		"Found 3 errors in 1 file (checked 1 source file)",
		"1 file would be reformatted, 2 files already formatted",
		"8 other errors were produced",
		"error: could not compile `tool` (lib) due to 2 previous errors",
		"test result: FAILED. 0 passed; 2 failed; 0 ignored",
		"error: recipe `lint` failed on line 2 with exit code 1",
	] {
		assert!(is_chatter(line), "{line}");
	}
	for line in ["error: linker cc not found", "cannot open 3 files"] {
		assert!(!is_chatter(line), "{line}");
	}
}

#[test]
fn place_of_a_log_or_of_a_passed_item_is_fine() {
	for (lead, rest) in [
		("ok ", " passed"),
		("INFO  opened ", ""),
		("2026-01-01 12:00:01,123 DEBUG ", " value is now 3"),
		("test ", " ... ok"),
		("checking ", " ..."),
	] {
		assert!(is_fine_place(lead, rest), "{lead}{rest}");
	}
	for (lead, rest) in [
		("", " unused variable 'ok'"),
		("ERROR ", " the check passed too early"),
		("Checking ", " failed"),
		("", ": argument passed twice"),
	] {
		assert!(!is_fine_place(lead, rest), "{lead}{rest}");
	}
	assert!(is_progress("Checking ", ""));
	assert!(!is_progress("Formatted ", ""));
}
