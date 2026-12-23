use crate::byte_search::byte_position_list;

const MAX_CHAR_LEN: usize = 4;

pub(crate) fn begins_with_word(text: &[u8]) -> bool {
	let head = text.get(..MAX_CHAR_LEN).unwrap_or(text);
	head.utf8_chunks()
		.next()
		.and_then(|chunk| chunk.valid().chars().next())
		.is_some_and(is_word_char)
}

pub(crate) fn ends_with_word(text: &[u8]) -> bool {
	let start = text.len().saturating_sub(MAX_CHAR_LEN);
	text.get(start..)
		.unwrap_or_default()
		.utf8_chunks()
		.last()
		.filter(|chunk| chunk.invalid().is_empty())
		.and_then(|chunk| chunk.valid().chars().next_back())
		.is_some_and(is_word_char)
}

pub(crate) fn is_word_char(character: char) -> bool {
	character == '_' || character.is_alphanumeric()
}

pub(crate) fn occurrence_list(
	content: &[u8],
	needle: &'static [u8],
) -> impl Iterator<Item = usize> {
	let first = needle.first().copied().unwrap_or_default();
	byte_position_list(content, first).filter(move |offset| {
		content
			.get(*offset..)
			.is_some_and(|rest| rest.starts_with(needle))
	})
}
