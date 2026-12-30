use std::iter;

use crate::byte_search::byte_position;

const CARRIAGE_RETURN_NEWLINE: &[u8] = b"\r\n";
const NEWLINE: &[u8] = b"\n";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Line<'content> {
	pub body: &'content [u8],
	pub number: u32,
	pub terminator: &'content [u8],
}

pub(crate) fn ends_line_by_carriage_return(content: &[u8]) -> bool {
	content.contains(&b'\r') && byte_position(content, b'\n').is_none()
}

pub(crate) fn line_list(content: &[u8]) -> impl Iterator<Item = Line<'_>> {
	let mut remaining = content;
	let mut number = 0_u32;
	iter::from_fn(move || {
		if remaining.is_empty() {
			return None;
		}
		let end =
			byte_position(remaining, b'\n').map_or(remaining.len(), |at| at.saturating_add(1));
		let (text, rest) = remaining.split_at_checked(end)?;
		remaining = rest;
		number = number.saturating_add(1);
		let (body, terminator) = split_terminator(text);
		Some(Line {
			body,
			number,
			terminator,
		})
	})
}

pub(crate) fn split_terminator(text: &[u8]) -> (&[u8], &[u8]) {
	[CARRIAGE_RETURN_NEWLINE, NEWLINE]
		.into_iter()
		.find_map(|terminator| Some((text.strip_suffix(terminator)?, terminator)))
		.unwrap_or((text, &[]))
}
