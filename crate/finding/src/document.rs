use std::iter;

use serde::Deserialize as _;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_json::Deserializer;

const FREE_LENGTH: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece<'text, D> {
	Document(D),
	Line(&'text str),
	Unread,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Span<'text> {
	Document(&'text str),
	Text(&'text str),
}

struct Search<'text> {
	budget: usize,
	rest: &'text str,
}

impl<'text> Search<'text> {
	fn line(&mut self) -> &'text str {
		let (line, after) = self.rest.split_once('\n').unwrap_or((self.rest, ""));
		self.rest = after;
		line
	}

	const fn new(text: &'text str) -> Self {
		Self {
			budget: text.len().saturating_add(FREE_LENGTH),
			rest: text,
		}
	}

	fn read<D>(&mut self) -> Option<(D, &'text str)>
	where
		D: DeserializeOwned,
	{
		let text = self.rest;
		let mut stream = Deserializer::from_str(text).into_iter::<D>();
		match stream.next()? {
			Ok(document) => {
				let (written, after) = text.split_at_checked(stream.byte_offset())?;
				let line_end = after.trim_start_matches([' ', '\t']);
				self.rest = line_end.strip_prefix('\n').unwrap_or(line_end);
				Some((document, written))
			}
			Err(failure) => {
				let read = read_length(text, failure.line(), failure.column());
				self.budget = self.budget.saturating_sub(read);
				None
			}
		}
	}

	fn starts_with(&self, start_list: &[char]) -> bool {
		self.rest
			.trim_start_matches([' ', '\t'])
			.starts_with(start_list)
	}
}

pub(crate) fn piece_list<D>(text: &str) -> Vec<Piece<'_, D>>
where
	D: DeserializeOwned,
{
	let mut piece_list = Vec::new();
	let mut search = Search::new(text);
	while !search.rest.is_empty() {
		if search.budget == 0 {
			piece_list.push(Piece::Unread);
			break;
		}
		let found = search
			.starts_with(&['{', '['])
			.then(|| search.read())
			.flatten();
		piece_list.push(match found {
			Some((document, _)) => Piece::Document(document),
			None => Piece::Line(search.line()),
		});
	}
	piece_list
}

pub(crate) fn position<'json, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
	D: serde::Deserializer<'json>,
{
	let number = Option::<serde_json::Number>::deserialize(deserializer)?;
	Ok(number
		.and_then(|found| found.as_u64())
		.and_then(|found| u32::try_from(found).ok())
		.filter(|found| *found > 0))
}

pub(crate) fn span_iter(text: &str) -> impl Iterator<Item = Span<'_>> {
	let mut search = Search::new(text);
	let mut found = None;
	iter::from_fn(move || {
		if let Some(document) = found.take() {
			return Some(Span::Document(document));
		}
		let start = search.rest;
		while !search.rest.is_empty() && search.budget > 0 {
			let before = search.rest;
			if holds_object(before)
				&& let Some((IgnoredAny, document)) = search.read()
			{
				let gap = start.get(..start.len().saturating_sub(before.len()))?;
				if gap.is_empty() {
					return Some(Span::Document(document));
				}
				found = Some(document);
				return Some(Span::Text(gap));
			}
			let _: &str = search.line();
		}
		search.rest = "";
		(!start.is_empty()).then_some(Span::Text(start))
	})
}

fn holds_object(text: &str) -> bool {
	let inside = text.trim_start_matches([' ', '\t']);
	inside.starts_with('{')
		|| inside
			.strip_prefix('[')
			.is_some_and(|list| list.trim_start().starts_with(['{', '[']))
}

fn read_length(text: &str, line: usize, column: usize) -> usize {
	text.split_inclusive('\n')
		.take(line.saturating_sub(1))
		.map(str::len)
		.sum::<usize>()
		.saturating_add(column)
		.max(1)
}
