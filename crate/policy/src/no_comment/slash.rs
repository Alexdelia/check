use super::comment::{Comment, CommentKind};
use super::cursor::Cursor;

pub(super) const BLOCK_CLOSING: &[u8] = b"*/";
pub(super) const BLOCK_OPENING: &[u8] = b"/*";
pub(super) const LINE_OPENING: &[u8] = b"//";

pub(super) fn slash_comment(cursor: &mut Cursor<'_>) -> Option<Comment> {
	if cursor.starts_with(LINE_OPENING) {
		return Some(cursor.line_comment());
	}
	cursor
		.starts_with(BLOCK_OPENING)
		.then(|| block_comment(cursor))
}

pub(super) fn block_comment(cursor: &mut Cursor<'_>) -> Comment {
	let start = cursor.position();
	cursor.advance(BLOCK_OPENING.len());
	if !cursor.skip_past(BLOCK_CLOSING) {
		cursor.advance(usize::MAX);
	}
	Comment {
		end: cursor.position(),
		kind: CommentKind::Block,
		start,
	}
}
