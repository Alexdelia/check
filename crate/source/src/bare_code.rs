use std::ops::Range;

use crate::lexer::Lexer;
use crate::token::Token;

const RAW_NAME_OPENING: &str = "r#";

#[must_use]
pub fn hidden_list(text: &str) -> Vec<Range<usize>> {
	let mut lexer = Lexer::new(text);
	let mut hidden_list = Vec::new();
	let shell_line = text.len().saturating_sub(lexer.rest.len());
	if shell_line > 0 {
		hidden_list.push(0..shell_line);
	}
	loop {
		lexer.rest = lexer.rest.trim_start();
		let rest = lexer.rest;
		if !lexer.next() {
			return hidden_list;
		}
		let length = rest.len().saturating_sub(lexer.rest.len());
		let is_code = matches!(
			lexer.token_list.last(),
			Some(Token::Sign(_) | Token::Word(_))
		) || rest.get(..length) == Some(RAW_NAME_OPENING);
		lexer.token_list.clear();
		if !is_code {
			let start = text.len().saturating_sub(rest.len());
			hidden_list.push(start..start.saturating_add(length));
		}
	}
}
