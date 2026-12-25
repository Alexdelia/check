use crate::cut_line::cut_line;

#[test]
fn long_line_is_cut_at_a_whole_character() {
	assert_eq!(cut_line(&"\u{e9}".repeat(300)), "\u{e9}".repeat(300));
	assert_eq!(
		cut_line(&"\u{e9}".repeat(301)),
		format!("{kept}...", kept = "\u{e9}".repeat(300))
	);
}
