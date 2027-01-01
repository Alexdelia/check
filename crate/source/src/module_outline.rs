use std::mem::take;

use serde::{Deserialize, Serialize};

use crate::argument::is_opening;
use crate::module_attribute::PathAttribute;
use crate::token::Token;
use crate::token_group::closes_group;
use crate::token_stream::TokenStream;

const BRANCH_MACRO: &str = "cfg_if";
const CHOICE_MACRO: &str = "cfg_select";
const DEEPEST_BLOCK: usize = 256;
const GLOBAL_ROOT: &str = "::";
const KEYWORD: &str = "mod";
const SKIP_SIGN: &str = "rustfmt";

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ModuleOutline {
	pub is_skipped: bool,
	pub item_list: Vec<ModuleItem>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ModuleItem {
	pub conditional_path_list: Vec<String>,
	pub folder_list: Vec<InlineModule>,
	pub name: String,
	pub path: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum InlineModule {
	Name(String),
	Path(String),
}

#[derive(Debug)]
enum Block {
	Branch,
	Macro,
	Module,
}

#[derive(Debug)]
struct Reader<'text> {
	attribute: PathAttribute,
	block_list: Vec<Block>,
	folder_list: Vec<InlineModule>,
	outline: ModuleOutline,
	token_stream: TokenStream<'text>,
}

impl ModuleOutline {
	#[must_use]
	pub fn of(text: &str) -> Self {
		if !text.contains(KEYWORD) && !text.contains(SKIP_SIGN) {
			return Self::default();
		}
		Reader::new(text).read()
	}
}

impl<'text> Reader<'text> {
	fn close(&mut self) {
		if matches!(self.block_list.pop(), Some(Block::Module)) {
			drop(self.folder_list.pop());
		}
		self.attribute = PathAttribute::default();
	}

	fn declare(&mut self, name: String) {
		let attribute = take(&mut self.attribute);
		if attribute.is_skipped {
			return;
		}
		self.outline.item_list.push(ModuleItem {
			conditional_path_list: attribute.conditional_path_list,
			folder_list: self.folder_list.clone(),
			name,
			path: attribute.path,
		});
	}

	fn enter(&mut self, name: String) {
		let outer = take(&mut self.attribute);
		if outer.is_skipped || self.block_list.len() >= DEEPEST_BLOCK {
			self.token_stream.skip_group();
			return;
		}
		let inner = self.inner_attribute();
		if inner.is_skipped {
			self.token_stream.skip_group();
			return;
		}
		self.folder_list.push(
			outer
				.path
				.or(inner.path)
				.map_or(InlineModule::Name(name), InlineModule::Path),
		);
		self.block_list.push(Block::Module);
	}

	fn holds_module(&mut self, first: &str, last: &str) -> bool {
		if first == BRANCH_MACRO {
			return self
				.token_stream
				.peek(2)
				.is_some_and(|token| token.is_word("if"))
				&& self
					.token_stream
					.peek(3)
					.is_some_and(|token| token.is_sign('#'));
		}
		last == CHOICE_MACRO
			&& self
				.token_stream
				.peek(2)
				.is_some_and(|token| !token.is_sign('{'))
	}

	fn inner_attribute(&mut self) -> PathAttribute {
		let mut attribute = PathAttribute::default();
		while self.token_stream.takes("#![") {
			attribute.add(&self.token_stream.group());
		}
		attribute
	}

	fn new(text: &'text str) -> Self {
		Self {
			attribute: PathAttribute::default(),
			block_list: Vec::new(),
			folder_list: Vec::new(),
			outline: ModuleOutline::default(),
			token_stream: TokenStream::new(text),
		}
	}

	fn opens_macro(&mut self) -> bool {
		self.token_stream
			.peek(0)
			.is_some_and(|token| token.is_sign('!'))
			&& self.token_stream.peek(1).is_some_and(is_opening)
	}

	fn path_end(&mut self, first: &str) -> String {
		let mut last = first.to_owned();
		while self
			.token_stream
			.peek(2)
			.is_some_and(|token| token.word().is_some())
			&& self.token_stream.takes("::")
		{
			if let Some(Token::Word(name)) = self.token_stream.next() {
				last = name;
			}
		}
		last
	}

	fn read(mut self) -> ModuleOutline {
		self.outline.is_skipped = self.inner_attribute().is_skipped;
		while let Some(first) = self.token_stream.next() {
			if matches!(self.block_list.last(), Some(Block::Macro)) {
				self.read_macro(&first);
			} else {
				self.read_item(&first);
			}
		}
		self.outline
	}

	fn read_attribute(&mut self) {
		if self.token_stream.takes("![") {
			self.token_stream.skip_group();
			return;
		}
		if self.token_stream.takes("[") {
			self.attribute.add(&self.token_stream.group());
		}
	}

	fn read_item(&mut self, first: &Token) {
		if first.is_sign('#') {
			self.read_attribute();
			return;
		}
		if first.is_sign(':') && self.token_stream.takes(":") {
			self.read_rooted_path();
			return;
		}
		if first.is_word(KEYWORD) && self.read_module() {
			return;
		}
		match first.word() {
			Some(word) => self.read_path(word, word),
			None => self.read_other(first),
		}
	}

	fn read_macro(&mut self, first: &Token) {
		if first.is_sign('{') {
			self.block_list.push(Block::Branch);
			return;
		}
		if is_opening(first) {
			self.token_stream.skip_group();
		}
		if closes_group(first) {
			self.close();
		}
	}

	fn read_module(&mut self) -> bool {
		let end = self.token_stream.peek(1).cloned();
		let Some(name) = self
			.token_stream
			.peek(0)
			.and_then(Token::word)
			.map(str::to_owned)
		else {
			return false;
		};
		match end {
			Some(Token::Sign(';')) => {
				drop(self.token_stream.next());
				self.declare(name);
			}
			Some(Token::Sign('{')) => {
				drop(self.token_stream.next());
				drop(self.token_stream.next());
				self.enter(name);
			}
			_ => return false,
		}
		true
	}

	fn read_other(&mut self, first: &Token) {
		if first.is_sign('}') {
			self.close();
			return;
		}
		if first.is_sign(';') || first.is_sign('{') {
			self.attribute = PathAttribute::default();
		}
		if is_opening(first) {
			self.token_stream.skip_group();
		}
	}

	fn read_path(&mut self, root: &str, word: &str) {
		let last = self.path_end(word);
		let is_followed = !matches!(self.block_list.last(), Some(Block::Branch));
		if is_followed && self.opens_macro() && self.holds_module(root, &last) {
			drop(self.token_stream.next());
			drop(self.token_stream.next());
			self.attribute = PathAttribute::default();
			self.block_list.push(Block::Macro);
		}
	}

	fn read_rooted_path(&mut self) {
		let Some(word) = self
			.token_stream
			.peek(0)
			.and_then(Token::word)
			.map(str::to_owned)
		else {
			return;
		};
		drop(self.token_stream.next());
		self.read_path(GLOBAL_ROOT, &word);
	}
}
