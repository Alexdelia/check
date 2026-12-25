use crate::argument::{
	after_macro, is_closing, is_opening, is_plain_path, joined_list, package_folder_end,
};
use crate::token::Token;

const ATTRIBUTE_LIST: [&str; 2] = ["cfg_attr", DOCUMENTATION];
const DOCUMENTATION: &str = "doc";
const INCLUDE_LIST: [&str; 3] = ["include", "include_bytes", "include_str"];
const MODULE_PATH: &str = "path";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inclusion<'code> {
	pub is_from_package: bool,
	pub literal_list: Vec<&'code str>,
}

impl<'code> Inclusion<'code> {
	fn of(argument: &'code [Token]) -> Option<Self> {
		match argument {
			[borrow, rest @ ..] if borrow.is_sign('&') => return Self::of(rest),
			[Token::Literal(text), end, ..] if is_closing(end) => {
				return Some(Self {
					is_from_package: false,
					literal_list: vec![text],
				});
			}
			_ => {}
		}
		let joined = after_macro(argument, "concat")?;
		if let Some(rest) = package_folder_end(joined) {
			return Some(Self {
				is_from_package: true,
				literal_list: joined_list(rest)?,
			});
		}
		let (first, rest) = joined.split_first()?;
		let mut literal_list = vec![first.literal()?];
		literal_list.extend(joined_list(rest)?);
		Some(Self {
			is_from_package: false,
			literal_list,
		})
	}

	#[must_use]
	pub fn path(&self) -> String {
		self.literal_list.concat()
	}
}

pub(crate) fn hides_inclusion(token_list: &[Token], text: &str) -> bool {
	rest_list(token_list).any(|rest| is_opaque_include(rest) || is_opaque_documentation(rest))
		|| inclusion_list(token_list)
			.iter()
			.flat_map(|inclusion| &inclusion.literal_list)
			.any(|literal| !text.contains(literal))
}

pub(crate) fn inclusion_list(token_list: &[Token]) -> Vec<Inclusion<'_>> {
	rest_list(token_list)
		.filter_map(|rest| Inclusion::of(include_argument(rest).or_else(|| module_path(rest))?))
		.collect()
}

fn attribute_length(rest: &[Token]) -> usize {
	let mut depth = 0_usize;
	rest.iter()
		.position(|token| {
			if token.is_sign('[') {
				depth = depth.saturating_add(1);
			}
			if token.is_sign(']') {
				depth = depth.saturating_sub(1);
				return depth == 0;
			}
			false
		})
		.unwrap_or(rest.len())
}

fn include_argument(rest: &[Token]) -> Option<&[Token]> {
	match rest {
		[Token::Word(name), call, opening, argument @ ..]
			if INCLUDE_LIST.contains(&name.as_str())
				&& call.is_sign('!')
				&& is_opening(opening) =>
		{
			Some(argument)
		}
		_ => None,
	}
}

fn is_attribute_start(rest: &[Token]) -> bool {
	let inside = match rest {
		[hash, call, opening, inside @ ..]
			if hash.is_sign('#') && call.is_sign('!') && opening.is_sign('[') =>
		{
			inside
		}
		[hash, opening, inside @ ..] if hash.is_sign('#') && opening.is_sign('[') => inside,
		_ => return false,
	};
	inside
		.first()
		.and_then(Token::word)
		.is_some_and(|word| ATTRIBUTE_LIST.contains(&word))
}

fn is_known_documentation(value: &[Token]) -> bool {
	matches!(value, [Token::Literal(_), ..]) || include_argument(value).is_some()
}

fn is_opaque_documentation(rest: &[Token]) -> bool {
	is_attribute_start(rest)
		&& (0..attribute_length(rest))
			.filter_map(|at| rest.get(at..))
			.any(|inside| match inside {
				[name, equal, value @ ..] => {
					name.is_word(DOCUMENTATION)
						&& equal.is_sign('=')
						&& !is_known_documentation(value)
				}
				_ => false,
			})
}

fn is_opaque_include(rest: &[Token]) -> bool {
	include_argument(rest).is_some_and(|argument| !is_plain_path(argument))
}

fn module_path(rest: &[Token]) -> Option<&[Token]> {
	match rest {
		[before, name, equal, value @ ..]
			if (before.is_sign('[') || before.is_sign(','))
				&& name.is_word(MODULE_PATH)
				&& equal.is_sign('=') =>
		{
			Some(value)
		}
		_ => None,
	}
}

fn rest_list(token_list: &[Token]) -> impl Iterator<Item = &[Token]> {
	(0..token_list.len()).filter_map(|at| token_list.get(at..))
}
