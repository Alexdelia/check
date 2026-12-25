use crate::token::Token;

const CLOSING_LIST: [char; 4] = [')', ',', ']', '}'];
const OPENING_LIST: [char; 3] = ['(', '[', '{'];
const PACKAGE_VARIABLE: &str = "CARGO_MANIFEST_DIR";

pub(crate) fn after_macro<'token>(
	token_list: &'token [Token],
	name: &str,
) -> Option<&'token [Token]> {
	match token_list {
		[word, call, opening, rest @ ..]
			if word.is_word(name) && call.is_sign('!') && is_opening(opening) =>
		{
			Some(rest)
		}
		_ => None,
	}
}

pub(crate) fn is_closing(token: &Token) -> bool {
	CLOSING_LIST.iter().any(|sign| token.is_sign(*sign))
}

pub(crate) fn is_opening(token: &Token) -> bool {
	OPENING_LIST.iter().any(|sign| token.is_sign(*sign))
}

pub(crate) fn is_plain_path(argument: &[Token]) -> bool {
	match argument {
		[borrow, rest @ ..] if borrow.is_sign('&') => is_plain_path(rest),
		[Token::Literal(_), end, ..] => is_closing(end),
		_ => is_package_path(argument),
	}
}

pub(crate) fn is_plain_path_inside(argument: &[Token]) -> bool {
	let is_inside = |text: &str| !text.contains("..") && !text.starts_with('/');
	match argument {
		[borrow, rest @ ..] if borrow.is_sign('&') => is_plain_path_inside(rest),
		[Token::Literal(text), end, ..] => is_closing(end) && is_inside(text),
		_ => {
			is_package_path(argument)
				&& argument
					.iter()
					.take_while(|token| !token.is_sign(';'))
					.filter_map(Token::literal)
					.all(|text| !text.contains(".."))
		}
	}
}

pub(crate) fn package_folder_end(argument: &[Token]) -> Option<&[Token]> {
	match after_macro(argument, "env")? {
		[Token::Literal(name), end, rest @ ..] if name == PACKAGE_VARIABLE && is_closing(end) => {
			Some(rest)
		}
		_ => None,
	}
}

fn is_package_path(argument: &[Token]) -> bool {
	if let Some(rest) = package_folder_end(argument) {
		return rest.first().is_some_and(is_closing);
	}
	after_macro(argument, "concat")
		.and_then(package_folder_end)
		.and_then(joined_list)
		.is_some_and(|literal_list| ends_with_a_name(&literal_list))
}

fn ends_with_a_name(literal_list: &[&str]) -> bool {
	const SEPARATOR: char = '/';
	match literal_list {
		[.., before, last] => before.ends_with(SEPARATOR) || last.contains(SEPARATOR),
		_ => true,
	}
}

pub(crate) fn joined_list(rest: &[Token]) -> Option<Vec<&str>> {
	let mut literal_list = Vec::new();
	let mut following = rest;
	loop {
		following = match following {
			[comma, Token::Literal(text), after @ ..] if comma.is_sign(',') => {
				literal_list.push(text.as_str());
				after
			}
			[comma, end, after, ..] if comma.is_sign(',') => {
				return (is_closing(end) && is_closing(after)).then_some(literal_list);
			}
			[end, after, ..] => {
				return (is_closing(end) && is_closing(after)).then_some(literal_list);
			}
			_ => return None,
		};
	}
}
