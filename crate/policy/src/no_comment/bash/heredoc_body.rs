use std::mem;

use super::frame::Frame;
use super::lexer::Lexer;

const MISSED_LIMIT: usize = 32;
const NESTED_LIMIT: usize = 8;

pub(super) fn heredoc_body(lexer: &mut Lexer<'_>, byte: u8) {
	if byte == b'"' {
		lexer.cursor.advance(1);
	} else {
		lexer.expansion(byte, true);
	}
}

pub(super) fn skip_heredoc_list(lexer: &mut Lexer<'_>) {
	for heredoc in mem::take(&mut lexer.heredoc_list) {
		if lexer.missed_heredoc_count == MISSED_LIMIT {
			return;
		}
		let Some(len) = heredoc.len(lexer.cursor.rest()) else {
			lexer.missed_heredoc_count = lexer.missed_heredoc_count.saturating_add(1);
			continue;
		};
		if heredoc.expands && lexer.heredoc_depth < NESTED_LIMIT {
			let mut body = Lexer::new(lexer.cursor.limited(len));
			body.frame_list.push(Frame::HeredocBody);
			body.heredoc_depth = lexer.heredoc_depth.saturating_add(1);
			body.misread_arithmetic_count = lexer.misread_arithmetic_count;
			body.missed_heredoc_count = lexer.missed_heredoc_count;
			body.read();
			lexer.comment_list.append(&mut body.comment_list);
			lexer.misread_arithmetic_count = body.misread_arithmetic_count;
			lexer.missed_heredoc_count = body.missed_heredoc_count;
		}
		lexer.cursor.advance(len);
	}
}
