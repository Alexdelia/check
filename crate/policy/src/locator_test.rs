use crate::locator::{Location, Locator, column_after};

#[test]
fn locator_counts_lines_and_characters_from_one() {
	let content = "a\n\u{e9}\u{2192}b\n".as_bytes();
	let mut locator = Locator::new(content);
	assert_eq!(locator.locate(0), Location { column: 1, line: 1 });
	assert_eq!(locator.locate(2), Location { column: 1, line: 2 });
	assert_eq!(locator.locate(7), Location { column: 3, line: 2 });
}

#[test]
fn locator_goes_back_and_stops_at_the_end() {
	let mut locator = Locator::new(b"a\nb");
	assert_eq!(locator.locate(9), Location { column: 2, line: 2 });
	assert_eq!(locator.locate(1), Location { column: 2, line: 1 });
}

#[test]
fn column_after_is_the_column_following_the_prefix() {
	assert_eq!(column_after(b""), 1);
	assert_eq!(column_after("\u{e9}a".as_bytes()), 3);
}
