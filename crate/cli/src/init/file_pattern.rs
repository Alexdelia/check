use std::iter::Peekable;
use std::str::Chars;

const ALTERNATIVE_LIMIT: usize = 64;
const GLOB_SIGN_LIST: [char; 9] = ['!', '*', ',', '?', '[', '\\', ']', '{', '}'];
const RECURSIVE: &str = "**";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
	AnyLetter,
	AnyName,
	AnyText,
	End,
	Letter(char),
	Start,
}

type Sequence = Vec<Piece>;

pub(crate) fn glob_list(expression: &str) -> Option<Vec<String>> {
	let text = expression
		.strip_prefix("(?x)")
		.map_or_else(|| expression.to_owned(), without_space);
	let mut letter_iter = text.chars().peekable();
	let alternative_list = alternatives(&mut letter_iter, 0)?;
	if letter_iter.next().is_some() {
		return None;
	}
	let mut found = Vec::new();
	for sequence in alternative_list {
		for glob in globs_of(&sequence)? {
			if !found.contains(&glob) {
				found.push(glob);
			}
		}
	}
	Some(found)
}

fn alternatives(letter_iter: &mut Peekable<Chars<'_>>, depth: usize) -> Option<Vec<Sequence>> {
	let mut done = Vec::new();
	let mut current = vec![Sequence::new()];
	while let Some(&letter) = letter_iter.peek() {
		if letter == ')' {
			break;
		}
		let _: Option<char> = letter_iter.next();
		if letter == '|' {
			done.append(&mut current);
			current.push(Sequence::new());
			continue;
		}
		let part_list = repeated(atom(letter, letter_iter, depth)?, letter_iter)?;
		current = current
			.iter()
			.flat_map(|before| {
				part_list
					.iter()
					.map(|part| [before.as_slice(), part.as_slice()].concat())
			})
			.collect();
		if current.len() > ALTERNATIVE_LIMIT {
			return None;
		}
	}
	done.append(&mut current);
	(done.len() <= ALTERNATIVE_LIMIT).then_some(done)
}

fn atom(
	letter: char,
	letter_iter: &mut Peekable<Chars<'_>>,
	depth: usize,
) -> Option<Vec<Sequence>> {
	let piece = match letter {
		'(' => {
			if letter_iter.next_if_eq(&'?').is_some() {
				let _: char = letter_iter.next_if_eq(&':')?;
			}
			let inner = alternatives(letter_iter, depth.saturating_add(1))?;
			let _: char = letter_iter.next_if_eq(&')')?;
			return Some(inner);
		}
		'^' => Piece::Start,
		'$' => Piece::End,
		'.' => Piece::AnyLetter,
		'\\' => match letter_iter.next()? {
			'Z' | 'z' => Piece::End,
			'A' => Piece::Start,
			escaped if !escaped.is_ascii_alphanumeric() => Piece::Letter(escaped),
			_ => return None,
		},
		'[' => {
			let class: String = letter_iter
				.by_ref()
				.take_while(|&inner| inner != ']')
				.collect();
			let single = class.strip_prefix('\\').unwrap_or(&class);
			let mut inner = single.chars();
			match (class.as_str(), inner.next(), inner.next()) {
				("^/", _, _) => Piece::AnyName,
				(_, Some(only), None) if only != '^' => Piece::Letter(only),
				_ => return None,
			}
		}
		'*' | '+' | '?' | '{' | '}' | ']' => return None,
		_ => Piece::Letter(letter),
	};
	Some(vec![vec![piece]])
}

fn repeated(
	part_list: Vec<Sequence>,
	letter_iter: &mut Peekable<Chars<'_>>,
) -> Option<Vec<Sequence>> {
	let single = match part_list.as_slice() {
		[sequence] => match sequence.as_slice() {
			[piece] => Some(piece.clone()),
			_ => None,
		},
		_ => None,
	};
	let whole = |piece: &Piece| match piece {
		Piece::AnyLetter => Some(Piece::AnyText),
		Piece::AnyName => Some(Piece::AnyName),
		Piece::AnyText | Piece::End | Piece::Letter(_) | Piece::Start => None,
	};
	if letter_iter.next_if_eq(&'?').is_some() {
		return Some([vec![Sequence::new()], part_list].concat());
	}
	if letter_iter.next_if_eq(&'*').is_some() {
		return Some(vec![vec![whole(&single?)?]]);
	}
	if letter_iter.next_if_eq(&'+').is_some() {
		return Some(vec![match single? {
			Piece::AnyLetter => vec![Piece::AnyLetter, Piece::AnyText],
			Piece::AnyName => vec![Piece::AnyLetter, Piece::AnyName],
			Piece::AnyText | Piece::End | Piece::Letter(_) | Piece::Start => return None,
		}]);
	}
	if letter_iter.peek() == Some(&'{') || single == Some(Piece::AnyName) {
		return None;
	}
	Some(part_list)
}

fn globs_of(sequence: &[Piece]) -> Option<Vec<String>> {
	let mut body = sequence;
	let mut whole = Sequence::new();
	if let Some(rest) = body.strip_prefix(&[Piece::Start]) {
		body = rest;
	} else {
		whole.push(Piece::AnyText);
	}
	let is_ended = body.last() == Some(&Piece::End);
	if is_ended {
		body = body.split_last()?.1;
	}
	whole.extend_from_slice(body);
	if !is_ended {
		whole.push(Piece::AnyText);
	}
	if whole.contains(&Piece::Start) || whole.contains(&Piece::End) {
		return None;
	}
	whole.dedup_by(|left, right| *left == Piece::AnyText && *right == Piece::AnyText);
	written(&whole)
}

fn written(piece_list: &[Piece]) -> Option<Vec<String>> {
	if *piece_list == [Piece::AnyText] {
		return Some(vec![RECURSIVE.to_owned()]);
	}
	let mut text_list = vec![String::new()];
	let last = piece_list.len().saturating_sub(1);
	for (position, piece) in piece_list.iter().enumerate() {
		text_list = text_list
			.iter()
			.flat_map(|text| extended(text, piece, position == 0, position == last))
			.collect();
		if text_list.len() > ALTERNATIVE_LIMIT {
			return None;
		}
	}
	text_list.into_iter().map(|text| placed(&text)).collect()
}

fn extended(text: &str, piece: &Piece, is_first: bool, is_last: bool) -> Vec<String> {
	match piece {
		Piece::AnyLetter => vec![format!("{text}?")],
		Piece::AnyName => vec![format!("{text}*")],
		Piece::AnyText if is_first => vec!["**/*".to_owned()],
		Piece::AnyText if is_last && text.ends_with('/') => vec![format!("{text}{RECURSIVE}")],
		Piece::AnyText if is_last => vec![format!("{text}*"), format!("{text}*/{RECURSIVE}")],
		Piece::AnyText if text.ends_with('/') => vec![format!("{text}{RECURSIVE}/*")],
		Piece::AnyText => vec![format!("{text}*"), format!("{text}*/{RECURSIVE}/*")],
		Piece::Letter(letter) if GLOB_SIGN_LIST.contains(letter) => {
			vec![format!("{text}\\{letter}")]
		}
		Piece::Letter(letter) => vec![format!("{text}{letter}")],
		Piece::End | Piece::Start => Vec::new(),
	}
}

fn placed(text: &str) -> Option<String> {
	if let Some(name) = text
		.strip_prefix("**/")
		.filter(|name| !name.is_empty() && !name.contains('/'))
	{
		return Some(name.to_owned());
	}
	if text.is_empty() {
		return None;
	}
	Some(if text.contains('/') {
		text.to_owned()
	} else {
		format!("/{text}")
	})
}

fn without_space(text: &str) -> String {
	text.lines()
		.map(|line| line.split(" #").next().unwrap_or_default())
		.flat_map(str::chars)
		.filter(|letter| !letter.is_whitespace())
		.collect()
}
