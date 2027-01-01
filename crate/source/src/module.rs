use std::iter;
use std::mem::take;

use crate::token::Token;

const BRANCH: &str = "else";
const CONDITION: &str = "cfg";
const CONDITIONAL_ATTRIBUTE: &str = "cfg_attr";
const CONDITION_LIST: [&str; 2] = [CONDITION, CONDITIONAL_ATTRIBUTE];
const CLOSING_LIST: [char; 3] = [')', ']', '}'];
const CONDITION_MACRO: &str = "cfg_if";
const KEYWORD: &str = "mod";
const OPENING_LIST: [char; 3] = ['(', '[', '{'];
const PATH: &str = "path";
const SOURCE_EXTENSION: &str = ".rs";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Module {
	pub condition_list: Vec<String>,
	pub is_in_macro: bool,
	pub name_list: Vec<String>,
	pub path_list: Vec<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ModuleSearch {
	pub declared_list: Vec<Module>,
	pub named_by_macro: bool,
	pub possible_list: Vec<Module>,
}

#[derive(Debug, Default)]
struct Block {
	condition_list: Vec<String>,
	name: Option<String>,
}

#[derive(Debug, Default)]
struct Reader {
	block_list: Vec<Block>,
	file: Block,
	found: ModuleSearch,
	macro_rest: Option<usize>,
	next: Block,
	path_list: Vec<String>,
}

impl Reader {
	fn close(&mut self, follows: Option<&Token>) {
		let closed = self.block_list.pop().unwrap_or_default();
		self.reset();
		if follows.is_some_and(|token| token.is_word(BRANCH)) {
			self.next.condition_list = closed.condition_list;
		}
	}

	fn declare(&mut self, name: &str) {
		self.found.declared_list.push(Module {
			condition_list: iter::once(&self.file)
				.chain(&self.block_list)
				.chain([&self.next])
				.flat_map(|block| block.condition_list.iter().cloned())
				.collect(),
			is_in_macro: self.macro_rest.is_some(),
			name_list: self.name_list(name),
			path_list: take(&mut self.path_list),
		});
		self.reset();
	}

	fn enter_macro(&mut self, after: &[Token]) {
		if self.macro_rest.is_none()
			&& let Some(inside) = macro_inside(after)
		{
			self.macro_rest = Some(inside.len().saturating_sub(group_length(inside)));
		}
	}

	fn name_list(&self, name: &str) -> Vec<String> {
		self.block_list
			.iter()
			.filter_map(|block| block.name.clone())
			.chain([name.to_owned()])
			.collect()
	}

	fn open(&mut self) {
		let block = take(&mut self.next);
		self.block_list.push(block);
		self.path_list.clear();
	}

	fn possible(&mut self, token: &Token) {
		let (name_list, path_list) = match token {
			Token::Literal(path) if path.ends_with(SOURCE_EXTENSION) => {
				(Vec::new(), vec![path.clone()])
			}
			Token::Word(name) => (self.name_list(name), Vec::new()),
			Token::Documentation(_) | Token::Literal(_) | Token::Sign(_) => return,
		};
		self.found.possible_list.push(Module {
			condition_list: Vec::new(),
			is_in_macro: true,
			name_list,
			path_list,
		});
	}

	fn read_attribute(&mut self, inside: &[Token]) {
		let is_condition = inside
			.first()
			.and_then(Token::word)
			.is_some_and(|word| CONDITION_LIST.contains(&word));
		if is_condition {
			self.next.condition_list.extend(condition_word_list(inside));
		}
		self.path_list
			.extend(inside.windows(3).filter_map(|window| match window {
				[name, equal, value] if name.is_word(PATH) && equal.is_sign('=') => {
					value.literal().map(str::to_owned)
				}
				_ => None,
			}));
	}

	fn read_inner_attribute(&mut self, inside: &[Token]) {
		if inside.first().is_some_and(|name| name.is_word(CONDITION)) {
			self.block_list
				.last_mut()
				.unwrap_or(&mut self.file)
				.condition_list
				.extend(condition_word_list(inside));
		}
	}

	fn reset(&mut self) {
		self.next = Block::default();
		self.path_list.clear();
	}
}

pub(crate) fn module_search(token_list: &[Token]) -> ModuleSearch {
	let mut reader = Reader::default();
	let mut rest = token_list;
	while let Some((first, after)) = rest.split_first() {
		rest = after;
		if reader.macro_rest.is_some_and(|end| after.len() < end) {
			reader.macro_rest = None;
		}
		if reader.macro_rest.is_some() {
			reader.possible(first);
		}
		match after {
			[bang, opening, inside @ ..]
				if first.is_sign('#') && bang.is_sign('!') && opening.is_sign('[') =>
			{
				let (attribute, behind) = inside.split_at(group_length(inside));
				reader.read_inner_attribute(attribute);
				rest = behind;
			}
			[opening, inside @ ..] if first.is_sign('#') && opening.is_sign('[') => {
				let (attribute, behind) = inside.split_at(group_length(inside));
				reader.read_attribute(attribute);
				rest = behind;
			}
			[Token::Word(name), end, ..] if first.is_word(KEYWORD) && end.is_sign(';') => {
				reader.declare(name);
			}
			[Token::Word(name), opening, ..] if first.is_word(KEYWORD) && opening.is_sign('{') => {
				reader.next.name = Some(name.clone());
			}
			[dollar, Token::Word(_), end, ..]
				if first.is_word(KEYWORD) && dollar.is_sign('$') && end.is_sign(';') =>
			{
				reader.found.named_by_macro = true;
			}
			[call, ..] if call.is_sign('!') && !first.is_word(CONDITION_MACRO) => {
				reader.enter_macro(after);
			}
			_ if first.is_sign('{') => reader.open(),
			_ if first.is_sign('}') => reader.close(after.first()),
			_ if first.is_sign(';') => reader.reset(),
			_ => {}
		}
	}
	reader.found
}

fn condition(attribute: &[Token]) -> impl Iterator<Item = &Token> {
	let is_conditional = attribute
		.first()
		.is_some_and(|name| name.is_word(CONDITIONAL_ATTRIBUTE));
	let mut depth = 0_usize;
	attribute.iter().take_while(move |token| {
		if token.is_sign('(') {
			depth = depth.saturating_add(1);
		}
		if token.is_sign(')') {
			depth = depth.saturating_sub(1);
		}
		!(is_conditional && depth == 1 && token.is_sign(','))
	})
}

fn condition_word_list(attribute: &[Token]) -> impl Iterator<Item = String> {
	condition(attribute)
		.filter_map(Token::word)
		.map(str::to_owned)
}

fn group_length(inside: &[Token]) -> usize {
	let mut depth = 1_usize;
	inside
		.iter()
		.position(|token| {
			let is_one_of = |list: &[char]| list.iter().any(|sign| token.is_sign(*sign));
			depth = match (is_one_of(&OPENING_LIST), is_one_of(&CLOSING_LIST)) {
				(true, _) => depth.saturating_add(1),
				(false, true) => depth.saturating_sub(1),
				(false, false) => depth,
			};
			depth == 0
		})
		.unwrap_or(inside.len())
}

fn macro_inside(after: &[Token]) -> Option<&[Token]> {
	let is_opening = |token: &Token| OPENING_LIST.iter().any(|sign| token.is_sign(*sign));
	match after {
		[_, Token::Word(_), opening, inside @ ..] | [_, opening, inside @ ..]
			if is_opening(opening) =>
		{
			Some(inside)
		}
		_ => None,
	}
}
