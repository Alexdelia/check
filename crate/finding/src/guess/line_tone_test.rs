use crate::guess::line_tone::{PlaceTone, is_bad, is_chatter, is_progress, place_tone};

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
fn place_is_judged_by_the_text_in_front_of_it_and_a_whole_good_word() {
	for (lead, rest, tone) in [
		("ok ", " passed", PlaceTone::Fine),
		("test ", " ... ok", PlaceTone::Fine),
		("INFO  opened ", "", PlaceTone::Log),
		(
			"2026-01-01 12:00:01,123 DEBUG ",
			" value is now 3",
			PlaceTone::Log,
		),
		("checking ", " ...", PlaceTone::Log),
		("", " unused variable 'ok'", PlaceTone::Telling),
		("ERROR ", " the check passed too early", PlaceTone::Telling),
		("Checking ", " failed", PlaceTone::Telling),
		("", ": argument passed twice", PlaceTone::Telling),
		("", ": width of 100% is redundant here", PlaceTone::Telling),
		(
			"",
			": test passes None to a parameter ... done",
			PlaceTone::Telling,
		),
	] {
		assert_eq!(place_tone(lead, rest), tone, "{lead}{rest}");
	}
	assert!(is_progress("Checking ", ""));
	assert!(!is_progress("Formatted ", ""));
}
