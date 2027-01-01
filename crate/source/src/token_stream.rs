use std::collections::VecDeque;

use crate::lexer::Lexer;
use crate::token::Token;
use crate::token_group::depth_after;

#[derive(Debug)]
pub(crate) struct TokenStream<'text> {
	pub lexer: Lexer<'text>,
	pub waiting_list: VecDeque<Token>,
}

impl<'text> TokenStream<'text> {
	pub(crate) fn group(&mut self) -> Vec<Token> {
		let mut inside = Vec::new();
		self.read_group(|token| inside.push(token));
		inside
	}

	pub(crate) fn new(text: &'text str) -> Self {
		Self {
			lexer: Lexer::new(text),
			waiting_list: VecDeque::new(),
		}
	}

	pub(crate) fn peek(&mut self, position: usize) -> Option<&Token> {
		while self.waiting_list.len() <= position && self.lexer.next() {
			self.waiting_list.extend(
				self.lexer
					.token_list
					.drain(..)
					.filter(|token| !matches!(token, Token::Documentation(_))),
			);
		}
		self.waiting_list.get(position)
	}

	fn read_group(&mut self, mut keep: impl FnMut(Token)) {
		let mut depth = 1_usize;
		for token in self.by_ref() {
			depth = depth_after(depth, &token);
			if depth == 0 {
				return;
			}
			keep(token);
		}
	}

	pub(crate) fn skip_group(&mut self) {
		self.read_group(drop);
	}

	pub(crate) fn takes(&mut self, sign_list: &str) -> bool {
		let is_next = sign_list
			.chars()
			.enumerate()
			.all(|(position, sign)| self.peek(position).is_some_and(|token| token.is_sign(sign)));
		if is_next {
			drop(self.waiting_list.drain(..sign_list.len()));
		}
		is_next
	}
}

impl Iterator for TokenStream<'_> {
	type Item = Token;

	fn next(&mut self) -> Option<Token> {
		let _: &Token = self.peek(0)?;
		self.waiting_list.pop_front()
	}
}
