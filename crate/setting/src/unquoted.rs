const QUOTE_LIST: [u8; 2] = *b"\"'";

pub(crate) fn is_quote(byte: u8) -> bool {
	QUOTE_LIST.contains(&byte)
}

pub(crate) fn unquoted(word: &[u8]) -> &[u8] {
	let start = word.iter().take_while(|&&byte| is_quote(byte)).count();
	let bare = word.get(start..).unwrap_or_default();
	let quote_count = bare
		.iter()
		.rev()
		.take_while(|&&byte| is_quote(byte))
		.count();
	bare.get(..bare.len().saturating_sub(quote_count))
		.unwrap_or_default()
}
