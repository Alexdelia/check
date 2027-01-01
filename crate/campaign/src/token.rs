const COMMENT_START_LIST: [&str; 3] = ["//", "# ", "-- "];
const OPERATOR_LIST: [&str; 24] = [
	"..=", "===", "!==", "&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "->", "=>", "::", "..",
	"<<", ">>", "<", ">", "+", "-", "*", "%", "!",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TokenKind {
	Comment,
	Number,
	Operator,
	Space,
	String,
	Word,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Token<'text> {
	pub kind: TokenKind,
	pub start: usize,
	pub text: &'text str,
}

pub(crate) fn token_list(text: &str) -> Vec<Token<'_>> {
	let mut found = Vec::new();
	let mut rest = text;
	while let Some(first) = rest.chars().next() {
		let (kind, length) = first_token(rest, first);
		let Some((head, tail)) = rest.split_at_checked(length) else {
			return found;
		};
		let start = text.len().saturating_sub(rest.len());
		rest = tail;
		found.push(Token {
			kind,
			start,
			text: head,
		});
	}
	found
}

fn first_token(rest: &str, first: char) -> (TokenKind, usize) {
	let line = rest.split('\n').next().unwrap_or(rest);
	if COMMENT_START_LIST
		.iter()
		.any(|start| line.starts_with(start))
	{
		return (TokenKind::Comment, line.len());
	}
	if let Some(length) = string_length(line) {
		return (TokenKind::String, length);
	}
	if first.is_ascii_digit() {
		return (
			TokenKind::Number,
			length_while(rest, |character| character.is_ascii_digit()),
		);
	}
	if first.is_alphabetic() || first == '_' {
		return (
			TokenKind::Word,
			length_while(rest, |character| {
				character.is_alphanumeric() || character == '_'
			}),
		);
	}
	OPERATOR_LIST
		.iter()
		.find(|operator| rest.starts_with(**operator))
		.map_or_else(
			|| (TokenKind::Space, first.len_utf8()),
			|operator| (TokenKind::Operator, operator.len()),
		)
}

fn length_while<F>(text: &str, is_part: F) -> usize
where
	F: Fn(char) -> bool,
{
	text.find(|character| !is_part(character))
		.unwrap_or(text.len())
}

fn string_length(line: &str) -> Option<usize> {
	let quote = line
		.chars()
		.next()
		.filter(|first| matches!(first, '"' | '\''))?;
	let mut is_escaped = false;
	line.char_indices()
		.skip(1)
		.find(|(_, character)| {
			let is_end = *character == quote && !is_escaped;
			is_escaped = *character == '\\' && !is_escaped;
			is_end
		})
		.map(|(at, _)| at.saturating_add(1))
}
