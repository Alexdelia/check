use std::path::Path;

use crate::test_support::{assert_accepted, repaired, report, stated_report};
use crate::{FileState, LineEnding, Policy};

const PLAIN: Policy = Policy::LineEnding { ending: None };

const fn only(ending: LineEnding) -> Policy {
	Policy::LineEnding {
		ending: Some(ending),
	}
}

fn attribute(ending: LineEnding) -> FileState {
	FileState {
		ending: Some(ending),
		..FileState::default()
	}
}

#[test]
fn one_kind_of_line_end_passes() {
	assert_accepted(
		&PLAIN,
		"a.bat",
		&[
			"",
			"a",
			"a\nb\n",
			"a\r\nb\r\n",
			"a\r\nb",
			"a\rb\r",
			"a\rb\n",
		],
	);
}

#[test]
fn the_kind_most_lines_have_is_kept() {
	assert_eq!(
		report(&PLAIN, "a", "a\nb\r\nc\n"),
		["2: 1 line ends with crlf, the file is lf"]
	);
	assert_eq!(
		report(&PLAIN, "a", "a\r\nb\r\nc\nd"),
		["3: 1 line ends with lf, the file is crlf"]
	);
	assert_eq!(
		report(&PLAIN, "a", "a\r\nb\nc\r\nd\n"),
		["1: 2 lines end with crlf, the file is lf"]
	);
	assert_eq!(
		repaired(&PLAIN, "a", "a\nb\r\nc\nd"),
		Some("a\\nb\\nc\\nd".to_owned())
	);
	assert_eq!(
		repaired(&PLAIN, "a", "a\r\nb\r\nc\nd"),
		Some("a\\r\\nb\\r\\nc\\r\\nd".to_owned())
	);
}

#[test]
fn no_other_byte_changes() {
	assert_eq!(
		repaired(&PLAIN, "a", b"\xff \r a\t\nb\r\r\n\xe9\n"),
		Some("\\xff \\r a\\t\\nb\\n\\xe9\\n".to_owned())
	);
}

#[test]
fn the_wanted_kind_judges_a_file_of_one_kind_too() {
	let newline = only(LineEnding::Newline);
	assert_eq!(
		report(&newline, "a", "a\r\nb\r\n"),
		["1: 2 lines end with crlf, the file is lf"]
	);
	assert_eq!(
		repaired(&newline, "a", "a\r\nb\r\n"),
		Some("a\\nb\\n".to_owned())
	);
	assert_eq!(
		repaired(&only(LineEnding::CarriageReturnNewline), "a", "a\nb"),
		Some("a\\r\\nb".to_owned())
	);
}

#[test]
fn the_attribute_of_git_goes_before_the_key() {
	let newline = attribute(LineEnding::Newline);
	let long = attribute(LineEnding::CarriageReturnNewline);
	let wanted_long = only(LineEnding::CarriageReturnNewline);
	assert_eq!(
		stated_report(&wanted_long, "a", "a\r\n", &newline),
		["1: 1 line ends with crlf, the file is lf"]
	);
	assert_eq!(stated_report(&PLAIN, "a", "a\nb\n", &long), [""; 0]);
	assert_eq!(
		PLAIN.repair(Path::new("a"), b"a\nb\nc\r\n", &long),
		Some(b"a\r\nb\r\nc\r\n".to_vec())
	);
}

#[test]
fn what_is_no_text_is_left_alone() {
	assert_accepted(&PLAIN, "a.png", &["a\nb\r\n"]);
	assert_accepted(&PLAIN, "a", &[b"a\nb\r\n\x01".as_slice(), b"%PDF-1\nb\r\n"]);
}
