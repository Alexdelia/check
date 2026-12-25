use std::borrow::Cow;

use crate::answer::Answer;
use crate::argument::{Argument, ArgumentKind, descriptor_path};
use crate::cursor::Cursor;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Call<'line> {
	pub argument_list: Vec<Argument<'line>>,
	pub name: &'line [u8],
	pub number: u32,
	pub outcome: Outcome,
	pub process: u32,
	pub real_path: Cow<'line, [u8]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
	Done,
	Failed(Answer),
	Unknown,
}

impl<'line> Call<'line> {
	pub(crate) const fn is_done(&self) -> bool {
		matches!(self.outcome, Outcome::Done)
	}

	pub(crate) fn mentions(&self, needle: &[u8]) -> bool {
		self.argument_list
			.iter()
			.filter(|argument| argument.kind == ArgumentKind::Other)
			.any(|argument| {
				argument
					.value
					.windows(needle.len())
					.any(|window| window == needle)
			})
	}

	pub(crate) fn parse(line: &'line [u8]) -> Option<Self> {
		let mut cursor = Cursor::new(line);
		let process = cursor.number()?;
		cursor.skip_space();
		let name = cursor.word();
		if name.is_empty() || !cursor.take(b"(") {
			return None;
		}
		let argument_list = argument_list(&mut cursor)?;
		cursor.skip_space();
		if !cursor.take(b"= ") {
			return None;
		}
		let (outcome, number) = answer(&mut cursor)?;
		let real_path = if cursor.take(b"<") {
			descriptor_path(&mut cursor)?
		} else {
			Cow::default()
		};
		Some(Self {
			argument_list,
			name,
			number,
			outcome,
			process,
			real_path,
		})
	}
}

fn answer(cursor: &mut Cursor<'_>) -> Option<(Outcome, u32)> {
	if cursor.take(b"?") {
		Some((Outcome::Unknown, 0))
	} else if cursor.take(b"-1 ") {
		let error = Answer::of_error(cursor.word());
		cursor.take(b" (").then_some((Outcome::Failed(error), 0))
	} else {
		let number = cursor.number()?;
		Some((Outcome::Done, outer_number(cursor).unwrap_or(number)))
	}
}

fn argument_list<'line>(cursor: &mut Cursor<'line>) -> Option<Vec<Argument<'line>>> {
	let mut list = Vec::new();
	while !cursor.take(b")") {
		list.push(Argument::parse(cursor)?);
		if cursor.take(b",") {
			cursor.skip_space();
		}
	}
	Some(list)
}

fn outer_number(cursor: &mut Cursor<'_>) -> Option<u32> {
	cursor.take(b" /* ").then(|| cursor.number()).flatten()
}
