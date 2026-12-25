use super::lexer::Lexer;
use crate::no_comment::cursor::Cursor;

#[test]
fn heredoc_body_shares_the_misread_count_of_the_whole_file() {
	let misread = "$((echo a) b)\n";
	let content = format!("{misread}cat <<A\n{misread}cat\nA\n{misread}");
	let mut lexer = Lexer::new(Cursor::new(content.as_bytes()));
	lexer.read();
	assert_eq!(lexer.misread_arithmetic_count, 3);
}

#[test]
fn heredoc_body_shares_the_missed_count_of_the_whole_file() {
	let missed = "cat <<B\n";
	let content = format!("{missed}cat <<A\n$({missed})\nA\n{missed}");
	let mut lexer = Lexer::new(Cursor::new(content.as_bytes()));
	lexer.read();
	assert_eq!(lexer.missed_heredoc_count, 3);
}
