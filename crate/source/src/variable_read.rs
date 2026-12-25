use crate::argument::{after_macro, is_closing, is_opening};
use crate::token::Token;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct VariableRead<'code> {
	pub has_unknown: bool,
	pub name_list: Vec<&'code str>,
}

impl<'code> VariableRead<'code> {
	fn add(&mut self, argument: Option<&'code [Token]>) {
		match argument {
			Some([Token::Literal(name), end, ..]) if is_closing(end) => self.name_list.push(name),
			_ => self.has_unknown = true,
		}
	}
}

pub(crate) fn variable_read(token_list: &[Token]) -> VariableRead<'_> {
	let mut found = VariableRead::default();
	for rest in (0..token_list.len()).filter_map(|at| token_list.get(at..)) {
		match rest.first().and_then(Token::word) {
			Some("vars" | "vars_os") => found.has_unknown = true,
			Some("var" | "var_os") => found.add(argument_of_call(rest)),
			Some(name @ ("env" | "option_env")) => {
				if let Some(argument) = after_macro(rest, name) {
					found.add(Some(argument));
				}
			}
			_ => {}
		}
	}
	found
}

fn argument_of_call(rest: &[Token]) -> Option<&[Token]> {
	match rest {
		[_, opening, argument @ ..] if is_opening(opening) => Some(argument),
		_ => None,
	}
}
