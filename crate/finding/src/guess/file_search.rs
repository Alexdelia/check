use std::iter;

use crate::guess::resolver::{Known, Resolver};
use crate::word_break::{is_slash, is_word_break};

const PATH_SIGN_LIST: &[char] = &['.', '/', ':'];
const HIT_LIMIT: usize = 16;
const FILE_SCHEME: &str = "file:";
const PACKAGE_SCHEME: &str = "package:";
const SENTENCE_END: &[char] = &['.', '!', '?'];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Hit<'run> {
	pub end: usize,
	pub known: Known<'run>,
	pub start: usize,
}

impl Hit<'_> {
	pub(crate) fn is_path_like(&self) -> bool {
		self.known.path.contains(['.', '/']) || self.known.path.starts_with(char::is_uppercase)
	}
}

pub(crate) fn hit_iter<'line, 'run>(
	resolver: &'line Resolver<'run>,
	line: &'line str,
) -> impl Iterator<Item = Hit<'run>> + 'line {
	let mut at = if may_hold_path(line) { 0 } else { line.len() };
	iter::from_fn(move || {
		while let Some(rest) = line.get(at..).filter(|rest| !rest.is_empty()) {
			let length = rest.find(is_word_break).unwrap_or(rest.len());
			let start = at;
			let end = start.saturating_add(length);
			let step = rest
				.get(length..)
				.and_then(|after| after.chars().next())
				.map_or(1, char::len_utf8);
			at = end.saturating_add(step);
			if length > 0
				&& let Some(hit) = hit(resolver, line, start, end)
			{
				return Some(hit);
			}
		}
		None
	})
}

fn found<'run>(
	resolver: &Resolver<'run>,
	line: &str,
	start: usize,
	end: usize,
) -> Option<(usize, Known<'run>)> {
	let mut start_list = vec![word_start(line, start)?];
	for _ in 0..resolver.break_limit() {
		let nearest = start_list.last().copied()?;
		let Some(farther) = earlier_start(line, nearest) else {
			break;
		};
		start_list.push(farther);
	}
	let exact = start_list.iter().rev().find_map(|from| {
		let text = line.get(*from..end)?;
		Some((*from, resolver.exact(text)?))
	});
	let nearest = start_list.first().copied()?;
	exact
		.or_else(|| foreign_form(resolver, line, nearest, end).map(|path| (nearest, path)))
		.filter(|(from, _)| !is_in_address(line, *from))
}

fn earlier_start(line: &str, start: usize) -> Option<usize> {
	let before = line.get(..start)?;
	let gap = before.chars().next_back()?;
	word_start(line, start.checked_sub(gap.len_utf8())?)
}

fn foreign_form<'run>(
	resolver: &Resolver<'run>,
	line: &str,
	start: usize,
	end: usize,
) -> Option<Known<'run>> {
	let text = line.get(start..end)?;
	let before = line.get(..start)?;
	if before.ends_with(PACKAGE_SCHEME) {
		return resolver.package_file(text);
	}
	if let Some(relative) = text
		.strip_prefix("//")
		.filter(|_| before.ends_with(FILE_SCHEME))
	{
		return resolver.exact(relative);
	}
	resolver.unique_end(text)
}

fn hit<'run>(resolver: &Resolver<'run>, line: &str, start: usize, end: usize) -> Option<Hit<'run>> {
	let word = line.get(start..end)?;
	let written = if resolver.is_last_word(word) {
		word
	} else {
		let bare = word.trim_end_matches(SENTENCE_END);
		if bare.len() == word.len() || !resolver.is_last_word(bare) {
			return None;
		}
		bare
	};
	let known_end = start.saturating_add(written.len());
	let (from, known) = found(resolver, line, start, known_end)?;
	Some(Hit {
		end: known_end,
		known,
		start: from,
	})
}

pub(crate) fn hit_list<'run>(resolver: &Resolver<'run>, line: &str) -> Vec<Hit<'run>> {
	hit_iter(resolver, line).take(HIT_LIMIT).collect()
}

fn is_in_address(line: &str, start: usize) -> bool {
	let is_double = line.get(start..).is_some_and(|text| text.starts_with("//"));
	is_double
		&& line
			.get(..start)
			.is_some_and(|before| before.ends_with(':') && !before.ends_with(FILE_SCHEME))
}

fn may_hold_path(line: &str) -> bool {
	line.contains(PATH_SIGN_LIST) || line.contains(|character: char| character.is_ascii_uppercase())
}

fn word_start(line: &str, at: usize) -> Option<usize> {
	let before = line.get(..at)?;
	Some(
		before
			.char_indices()
			.rev()
			.find(|(_, character)| is_word_break(*character) && !is_slash(*character))
			.map_or(0, |(offset, character)| {
				offset.saturating_add(character.len_utf8())
			}),
	)
}
