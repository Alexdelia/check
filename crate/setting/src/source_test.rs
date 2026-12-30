use std::path::PathBuf;

use crate::source::Source;

fn position(text: &str, offset: usize) -> (u32, u32) {
	Source::new(PathBuf::from("a"), 0, text.to_owned()).position(offset)
}

#[test]
fn position_counts_lines_and_letters_from_1() {
	let text = "a\n\n\u{e9}bc\r\nd";
	for (offset, place) in [
		(0, (1, 1)),
		(1, (1, 2)),
		(2, (2, 1)),
		(3, (3, 1)),
		(5, (3, 2)),
		(7, (3, 4)),
		(9, (4, 1)),
		(10, (4, 2)),
	] {
		assert_eq!(position(text, offset), place, "{offset}");
	}
}

#[test]
fn position_of_an_empty_text_and_past_the_end_is_a_place() {
	assert_eq!(position("", 0), (1, 1));
	assert_eq!(position("a\n", 9), (2, 1));
}
