use super::comment::{Comment, CommentKind};
use super::cursor::{Cursor, is_word_byte};
use super::quote::skip_escaped;
use super::slash::{BLOCK_CLOSING, BLOCK_OPENING, LINE_OPENING};

const RAW_PREFIX_LIST: [&[u8]; 3] = [b"r", b"br", b"cr"];

pub(super) fn comment_list(content: &[u8]) -> Vec<Comment> {
	let mut comment_list = Vec::new();
	let mut cursor = Cursor::new(content);
	cursor.skip_script_shebang();
	while let Some(byte) = cursor.byte() {
		match byte {
			b'/' if cursor.starts_with(LINE_OPENING) => comment_list.push(cursor.line_comment()),
			b'/' if cursor.starts_with(BLOCK_OPENING) => {
				comment_list.push(nested_block(&mut cursor));
			}
			b'/' => cursor.advance(1),
			b'"' => skip_escaped(&mut cursor, b'"'),
			b'\'' => skip_char_or_lifetime(&mut cursor),
			_ if is_word_byte(byte) => skip_word(&mut cursor),
			_ => cursor.skip_while(is_plain),
		}
	}
	comment_list
}

const fn is_plain(byte: u8) -> bool {
	!is_word_byte(byte) && !matches!(byte, b'/' | b'"' | b'\'')
}

fn nested_block(cursor: &mut Cursor<'_>) -> Comment {
	let start = cursor.position();
	let mut depth = 0_usize;
	while cursor.byte().is_some() {
		if cursor.starts_with(BLOCK_OPENING) {
			depth = depth.saturating_add(1);
			cursor.advance(BLOCK_OPENING.len());
		} else if cursor.starts_with(BLOCK_CLOSING) {
			depth = depth.saturating_sub(1);
			cursor.advance(BLOCK_CLOSING.len());
			if depth == 0 {
				break;
			}
		} else {
			cursor.advance(1);
		}
	}
	Comment {
		end: cursor.position(),
		kind: CommentKind::Block,
		start,
	}
}

fn skip_char_or_lifetime(cursor: &mut Cursor<'_>) {
	if cursor.byte_at(1) == Some(b'\\') {
		cursor.advance(3);
		cursor.skip_while(|byte| !matches!(byte, b'\'' | b'\n'));
		cursor.advance(1);
		return;
	}
	let closing = cursor.byte_at(1).map_or(1, char_len).saturating_add(1);
	if cursor.byte_at(closing) == Some(b'\'') {
		cursor.advance(closing.saturating_add(1));
	} else {
		cursor.advance(1);
	}
}

const fn char_len(lead: u8) -> usize {
	match lead {
		0xC0..=0xDF => 2,
		0xE0..=0xEF => 3,
		0xF0..=0xF7 => 4,
		_ => 1,
	}
}

fn skip_word(cursor: &mut Cursor<'_>) {
	let word = cursor.word();
	let may_open_raw_string = matches!(cursor.byte(), Some(b'"' | b'#'));
	if !may_open_raw_string || !RAW_PREFIX_LIST.contains(&word) {
		return;
	}
	let hash_count = cursor
		.rest()
		.iter()
		.take_while(|byte| **byte == b'#')
		.count();
	if cursor.byte_at(hash_count) == Some(b'"') {
		cursor.advance(hash_count.saturating_add(1));
		skip_raw_string(cursor, hash_count);
	}
}

fn skip_raw_string(cursor: &mut Cursor<'_>, hash_count: usize) {
	while cursor.skip_past(b"\"") {
		let closing = cursor
			.rest()
			.iter()
			.take(hash_count)
			.take_while(|byte| **byte == b'#')
			.count();
		if closing == hash_count {
			cursor.advance(hash_count);
			return;
		}
	}
	cursor.advance(usize::MAX);
}
