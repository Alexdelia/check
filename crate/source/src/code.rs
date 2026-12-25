use crate::file_access::{FileAccess, file_access};
use crate::inclusion::{Inclusion, hides_inclusion, inclusion_list};
use crate::leaving::leaves;
use crate::lexer::token_list;
use crate::token::Token;
use crate::variable_read::{VariableRead, variable_read};

const DOCUMENTATION_WORD: &str = "doc";
const FENCE_LIST: [&str; 2] = ["```", "~~~"];
const HIDDEN_LINE: &str = "# ";
const INDENT_LIST: [&str; 2] = ["    ", "\t"];

#[derive(Clone, Debug)]
pub struct Code {
	text: String,
	token_list: Vec<Token>,
}

impl Code {
	#[must_use]
	pub fn example(&self) -> Option<Self> {
		let mut documentation = String::new();
		for (at, token) in self.token_list.iter().enumerate() {
			match token {
				Token::Literal(_) if !self.is_documentation_value(at) => {}
				Token::Documentation(text) | Token::Literal(text) => {
					documentation.push_str(text);
					documentation.push('\n');
				}
				Token::Sign(_) | Token::Word(_) => {}
			}
		}
		let example = example_text(&documentation);
		(!example.is_empty()).then(|| Self::of(&example))
	}

	#[must_use]
	pub fn file_access(&self) -> FileAccess {
		file_access(&self.token_list)
	}

	#[must_use]
	pub fn hides_inclusion(&self) -> bool {
		hides_inclusion(&self.token_list, &self.text)
	}

	#[must_use]
	pub fn includes_documentation(&self) -> bool {
		self.token_list.windows(3).any(|window| match window {
			[name, equal, value] => {
				name.is_word(DOCUMENTATION_WORD) && equal.is_sign('=') && value.word().is_some()
			}
			_ => false,
		})
	}

	#[must_use]
	pub fn inclusion_list(&self) -> Vec<Inclusion<'_>> {
		inclusion_list(&self.token_list)
	}

	fn is_documentation_value(&self, at: usize) -> bool {
		let before = |step: usize| self.token_list.get(at.checked_sub(step)?);
		before(1).is_some_and(|token| token.is_sign('='))
			&& before(2).is_some_and(|token| token.is_word(DOCUMENTATION_WORD))
	}

	#[must_use]
	pub fn leaves(&self) -> bool {
		leaves(&self.token_list)
	}

	pub fn literal_list(&self) -> impl Iterator<Item = &str> {
		self.token_list.iter().filter_map(Token::literal)
	}

	#[must_use]
	pub fn of(text: &str) -> Self {
		Self {
			text: text.to_owned(),
			token_list: token_list(text),
		}
	}

	#[must_use]
	pub fn variable_read(&self) -> VariableRead<'_> {
		variable_read(&self.token_list)
	}
}

fn example_text(documentation: &str) -> String {
	let mut example = String::new();
	let mut is_fenced = false;
	for line in documentation.lines() {
		let text = line.trim_start();
		let is_fence = FENCE_LIST.iter().any(|fence| text.starts_with(fence));
		let is_indented = INDENT_LIST.iter().any(|indent| line.starts_with(indent));
		if is_fence || is_fenced || is_indented {
			example.push_str(text.trim_start_matches(HIDDEN_LINE));
			example.push('\n');
		}
		is_fenced = is_fenced != is_fence;
	}
	example
}
