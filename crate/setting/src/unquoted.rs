const QUOTE_LIST: [u8; 2] = *b"\"'";

pub(crate) fn unquoted(word: &[u8]) -> &[u8] {
	let is_quote = |byte: &u8| QUOTE_LIST.contains(byte);
	let start = word.iter().take_while(|byte| is_quote(byte)).count();
	let bare = word.get(start..).unwrap_or_default();
	let quote_count = bare.iter().rev().take_while(|byte| is_quote(byte)).count();
	bare.get(..bare.len().saturating_sub(quote_count))
		.unwrap_or_default()
}
