use crate::file_access::{FileAccess, file_access};
use crate::inclusion::{Inclusion, hides_inclusion, inclusion_list};
use crate::lexer::token_list;
use crate::module::{ModuleSearch, module_search};
use crate::token::Token;

const DOCUMENTATION_WORD: &str = "doc";
const EXAMPLE_LIST: [&str; 4] = ["```", "~~~", "    ", "\t"];

#[derive(Clone, Debug)]
pub struct Code {
	text: String,
	token_list: Vec<Token>,
}

impl Code {
	#[must_use]
	pub fn file_access(&self) -> FileAccess {
		file_access(&self.token_list)
	}

	#[must_use]
	pub fn hides_inclusion(&self) -> bool {
		hides_inclusion(&self.token_list, &self.text)
	}

	#[must_use]
	pub fn holds_example(&self) -> bool {
		self.token_list.iter().any(|token| match token {
			Token::Documentation(text) => shows_code(text),
			Token::Literal(_) | Token::Sign(_) | Token::Word(_) => false,
		}) || self.token_list.windows(3).any(|window| match window {
			[name, equal, value] => {
				name.is_word(DOCUMENTATION_WORD)
					&& equal.is_sign('=')
					&& value.literal().is_none_or(shows_code)
			}
			_ => false,
		})
	}

	#[must_use]
	pub fn inclusion_list(&self) -> Vec<Inclusion<'_>> {
		inclusion_list(&self.token_list)
	}

	pub fn literal_list(&self) -> impl Iterator<Item = &str> {
		self.token_list.iter().filter_map(Token::literal)
	}

	#[must_use]
	pub fn module_search(&self) -> ModuleSearch {
		module_search(&self.token_list)
	}

	#[must_use]
	pub fn of(text: &str) -> Self {
		Self {
			text: text.to_owned(),
			token_list: token_list(text),
		}
	}
}

fn shows_code(documentation: &str) -> bool {
	EXAMPLE_LIST.iter().any(|sign| documentation.contains(sign))
}
