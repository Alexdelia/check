use crate::loss::is_lossy;

#[test]
fn end_that_was_cut_off_is_a_loss_at_any_size() {
	assert!(is_lossy(b"a = 1\nb = 2\n", b"a=1\nb =\n"));
	assert!(is_lossy("a = 1\n\u{e9}".as_bytes(), b"a = 1\n"));
	assert!(is_lossy(b"fn main() {}\nfn last() {}\n", b"fn main() {}\n"));
}

#[test]
fn format_that_moves_blanks_or_drops_the_last_sign_is_no_loss() {
	assert!(!is_lossy(b"let a = 1;\n", b"let a = 1\n"));
	assert!(!is_lossy(b"b\na\n", b"a\nb\n"));
	assert!(!is_lossy(b"a", b"a\n"));
	assert!(!is_lossy(b"a\n", b"a more\n"));
	assert!(!is_lossy(b"\n\n", b""));
}

#[test]
fn most_of_a_long_content_gone_is_a_loss() {
	let long = "a line of work\n".repeat(20);
	let half = "work of a line\n".repeat(10);

	assert!(is_lossy(long.as_bytes(), b"short\n"));
	assert!(!is_lossy(long.as_bytes(), half.as_bytes()));
	assert!(!is_lossy(b"some words\n", b"few\n"));
}
