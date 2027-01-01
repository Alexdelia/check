use std::cell::Cell;
use std::ops::Range;
use std::sync::LazyLock;

use crate::diagnostic_block::is_snippet;
use crate::guess::line_message::is_telling;
use crate::guess::line_tone::{is_bad, is_chatter, is_command};
use crate::matcher::Matcher;

const LINE_LENGTH_LIMIT: usize = 4096;
const LOOK_LIMIT: usize = 50;
const SNIPPET_SIGN_LIST: &[&str] = &["|", "..."];

static CARET: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^[\s|\x{2502}]*[\^~]+(?:[\s\^~-]|$)"));
static NUMBERED: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\s*(?:[0-9]+\t|[0-9]*\s*[\x{2502}\x{2503}]|>?\s*[0-9]+ ?\|)"));

pub(crate) struct Page<'text> {
	line_list: Vec<&'text str>,
	read_list: Vec<Cell<bool>>,
}

impl<'text> Page<'text> {
	pub(crate) fn above(&self, position: usize) -> Option<usize> {
		let limit = indent(self.line(position));
		self.look_up(position)
			.filter(|above| !self.is_blank(*above))
			.find(|above| indent(self.line(*above)) < limit)
	}

	pub(crate) fn below(&self, position: usize) -> impl Iterator<Item = usize> {
		(position.saturating_add(1)..self.len())
			.take(LOOK_LIMIT)
			.take_while(|below| !self.is_blank(*below))
	}

	pub(crate) fn deeper(&self, position: usize) -> Option<usize> {
		let next = position.saturating_add(1);
		let is_message = indent(self.line(next)) > indent(self.line(position))
			&& is_telling(self.line(next))
			&& !self.is_code(next);
		is_message.then_some(next)
	}

	pub(crate) fn heading(&self, position: usize) -> Option<usize> {
		self.look_up(position)
			.take_while(|above| !self.is_blank(*above))
			.find(|above| is_heading(self.line(*above)))
	}

	pub(crate) fn is_blank(&self, position: usize) -> bool {
		self.line(position).trim().is_empty()
	}

	pub(crate) fn is_code(&self, position: usize) -> bool {
		let line = self.line(position);
		(SNIPPET_SIGN_LIST.iter().any(|sign| line.contains(sign)) && is_snippet(line))
			|| is_numbered(line)
			|| is_marked(self.line(position.saturating_add(1)))
	}

	pub(crate) fn is_read(&self, position: usize) -> bool {
		self.read_list.get(position).is_some_and(Cell::get)
	}

	fn is_unread_bad(&self, position: usize) -> bool {
		let line = self.line(position);
		!self.is_read(position)
			&& is_bad(line)
			&& !is_command(line)
			&& !is_chatter(line)
			&& !self.is_code(position)
			&& !self.is_used_heading(position)
	}

	fn is_used_heading(&self, position: usize) -> bool {
		is_heading(self.line(position))
			&& (position.saturating_add(1)..self.len())
				.take(LOOK_LIMIT)
				.find(|next| !self.is_blank(*next))
				.is_some_and(|next| self.is_read(next))
	}

	pub(crate) const fn len(&self) -> usize {
		self.line_list.len()
	}

	pub(crate) fn line(&self, position: usize) -> &'text str {
		self.line_list.get(position).copied().unwrap_or_default()
	}

	fn look_up(&self, position: usize) -> impl Iterator<Item = usize> {
		(position.saturating_sub(LOOK_LIMIT)..position.min(self.len())).rev()
	}

	pub(crate) fn mark(&self, position: usize) -> &'text str {
		if let Some(is_read) = self.read_list.get(position) {
			is_read.set(true);
		}
		self.line(position)
	}

	pub(crate) fn mark_all(&self, range: Range<usize>) {
		for position in range {
			let _: &str = self.mark(position);
		}
	}

	pub(crate) fn new(text: &'text str) -> Self {
		let line_list: Vec<&str> = text.lines().map(shortened).collect();
		Self {
			read_list: line_list.iter().map(|_| Cell::new(false)).collect(),
			line_list,
		}
	}

	pub(crate) fn previous_message(&self, position: usize) -> Option<usize> {
		let previous = position.checked_sub(1)?;
		let line = self.line(previous);
		let is_message = is_telling(line)
			&& !self.is_read(previous)
			&& !is_command(line)
			&& indent(line) <= indent(self.line(position));
		is_message.then_some(previous)
	}

	pub(crate) fn tells_more(&self) -> bool {
		(0..self.len()).any(|position| self.is_unread_bad(position))
	}
}

pub(crate) fn indent(line: &str) -> usize {
	line.len().saturating_sub(line.trim_start().len())
}

pub(crate) fn shortened(line: &str) -> &str {
	line.get(..line.floor_char_boundary(LINE_LENGTH_LIMIT))
		.unwrap_or(line)
}

fn is_heading(line: &str) -> bool {
	line.trim_end().ends_with(':')
}

fn is_marked(line: &str) -> bool {
	line.contains(['^', '~']) && CARET.fits(line)
}

fn is_numbered(line: &str) -> bool {
	line.contains(['|', '\t', '\u{2502}', '\u{2503}']) && NUMBERED.fits(line)
}
