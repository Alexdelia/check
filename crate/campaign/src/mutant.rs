use std::iter;

use crate::random::Random;
use crate::token::{Token, TokenKind, token_list};

const ATTEMPT_COUNT: usize = 40;
const SWAP_LIST: [(&str, &str); 22] = [
	("==", "!="),
	("!=", "=="),
	("===", "!=="),
	("!==", "==="),
	("<", "<="),
	("<=", "<"),
	(">", ">="),
	(">=", ">"),
	("&&", "||"),
	("||", "&&"),
	("+", "-"),
	("-", "+"),
	("*", "+"),
	("%", "*"),
	("+=", "-="),
	("-=", "+="),
	("..", "..="),
	("..=", ".."),
	("true", "false"),
	("false", "true"),
	("True", "False"),
	("False", "True"),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MutantKind {
	Any,
	SameSize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Mutant {
	pub content: String,
	pub what: String,
}

struct Edit {
	end: usize,
	start: usize,
	text: String,
	what: String,
}

impl Edit {
	fn applied(self, text: &str) -> Option<Mutant> {
		let content = [text.get(..self.start)?, &self.text, text.get(self.end..)?].concat();
		let line = text
			.get(..self.start)?
			.matches('\n')
			.count()
			.saturating_add(1);
		(content != text).then(|| Mutant {
			content,
			what: format!("line {line}: {what}", what = self.what),
		})
	}

	fn of(token: &Token<'_>, text: String) -> Self {
		Self {
			end: token.start.saturating_add(token.text.len()),
			start: token.start,
			what: format!("`{before}` to `{text}`", before = shortened(token.text)),
			text,
		}
	}
}

pub(crate) fn mutant(text: &str, kind: MutantKind, random: &mut Random) -> Option<Mutant> {
	let token_list = token_list(text);
	iter::repeat_with(|| match kind {
		MutantKind::Any if random.chance(20) => line_edit(text, random),
		MutantKind::Any => token_edit(&token_list, random),
		MutantKind::SameSize => same_size_edit(&token_list, random),
	})
	.take(ATTEMPT_COUNT)
	.flatten()
	.find_map(|edit| edit.applied(text))
}

fn line_edit(text: &str, random: &mut Random) -> Option<Edit> {
	let mut start = 0_usize;
	let line_list: Vec<(usize, &str)> = text
		.split_inclusive('\n')
		.map(|line| {
			let at = start;
			start = start.saturating_add(line.len());
			(at, line)
		})
		.filter(|(_, line)| !line.trim().is_empty())
		.collect();
	let (at, line) = random.choice(&line_list).copied()?;
	let is_gone = random.chance(50);
	Some(Edit {
		end: at.saturating_add(line.len()),
		start: at,
		text: if is_gone {
			String::new()
		} else {
			line.repeat(2)
		},
		what: if is_gone {
			"gone".to_owned()
		} else {
			"twice".to_owned()
		},
	})
}

fn number_text(text: &str, random: &mut Random) -> Option<String> {
	let number: u64 = text.parse().ok()?;
	random
		.choice(&[number.saturating_add(1), number.saturating_sub(1), 0])
		.map(ToString::to_string)
}

fn other_character(character: char) -> Option<char> {
	match character {
		'9' | 'z' | 'Z' => Some('a'),
		'0'..='8' | 'a'..='y' | 'A'..='Y' => char::from_u32(u32::from(character).checked_add(1)?),
		_ => None,
	}
}

fn same_size_edit(token_list: &[Token<'_>], random: &mut Random) -> Option<Edit> {
	let token = random.choice(token_list)?;
	if !matches!(
		token.kind,
		TokenKind::Comment | TokenKind::Number | TokenKind::String
	) {
		return None;
	}
	let index = random.below(token.text.chars().count());
	let changed: String = token
		.text
		.chars()
		.enumerate()
		.map(|(at, character)| match other_character(character) {
			Some('a') if at == index && token.kind == TokenKind::Number => '1',
			Some(other) if at == index => other,
			Some(_) | None => character,
		})
		.collect();
	(changed != token.text).then(|| Edit::of(token, changed))
}

fn shortened(text: &str) -> String {
	text.chars().take(40).collect()
}

fn swapped(text: &str) -> Option<String> {
	SWAP_LIST
		.iter()
		.find(|(from, _)| *from == text)
		.map(|(_, to)| (*to).to_owned())
}

fn token_edit(token_list: &[Token<'_>], random: &mut Random) -> Option<Edit> {
	let token = random.choice(token_list)?;
	let text = match token.kind {
		TokenKind::Comment => Some(format!("{text} changed", text = token.text)),
		TokenKind::Number => number_text(token.text, random),
		TokenKind::Operator | TokenKind::Word => swapped(token.text),
		TokenKind::Space => None,
		TokenKind::String => {
			let quote = token.text.chars().next()?;
			let inner = token.text.strip_suffix(quote)?;
			Some(format!("{inner}x{quote}"))
		}
	}?;
	Some(Edit::of(token, text))
}
