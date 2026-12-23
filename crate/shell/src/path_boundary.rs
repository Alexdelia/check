const SLASH: u8 = b'/';

pub(crate) fn ends_path(after: &[u8]) -> bool {
	after.first().is_none_or(|byte| !is_name_byte(*byte))
}

const fn is_name_byte(byte: u8) -> bool {
	byte.is_ascii_alphanumeric()
		|| !byte.is_ascii()
		|| matches!(byte, b'-' | b'_' | b'.' | b'+' | b'@' | b'~' | b'%')
}

const fn is_option(word: &[u8]) -> bool {
	matches!(word, [] | [b'@'] | [b'-' | b'+', ..])
}

pub(crate) fn starts_path(before: &[u8]) -> bool {
	let parent = trimmed_end(before, |byte| byte == SLASH);
	if parent.len() == before.len() {
		let (outside, word) = before.split_at(trimmed_end(before, is_name_byte).len());
		!outside.ends_with(&[SLASH]) && is_option(word)
	} else {
		parent.last().is_none_or(|byte| !is_name_byte(*byte))
	}
}

fn trimmed_end(byte_list: &[u8], is_trimmed: impl Fn(u8) -> bool) -> &[u8] {
	let length = byte_list
		.iter()
		.rposition(|byte| !is_trimmed(*byte))
		.map_or(0, |last| last.saturating_add(1));
	byte_list.get(..length).unwrap_or_default()
}
