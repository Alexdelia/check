use crate::word::{begins_with_word, ends_with_word, occurrence_list};

#[test]
fn word_edge_reads_a_whole_character() {
	for word in ["a", "_", "9", "\u{e9}", "\u{4e2d}"] {
		assert!(begins_with_word(word.as_bytes()), "{word}");
		assert!(ends_with_word(word.as_bytes()), "{word}");
	}
	for other in ["", " ", "\u{2192}", "\u{1f600}"] {
		assert!(!begins_with_word(other.as_bytes()), "{other}");
		assert!(!ends_with_word(other.as_bytes()), "{other}");
	}
	assert!(!begins_with_word(b"\xffa"));
	assert!(!ends_with_word(b"a\xff"));
}

#[test]
fn occurrence_list_holds_every_start() {
	assert_eq!(
		occurrence_list(b"ab a ab", b"ab").collect::<Vec<_>>(),
		[0, 5]
	);
	assert_eq!(occurrence_list(b"a", b"ab").count(), 0);
}
