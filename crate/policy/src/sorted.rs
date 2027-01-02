use std::path::Path;

use crate::byte_order_mark::split_mark;
use crate::line::{Line, line_list};
use crate::requirement_name::{lists_requirements, requirement_name};
use crate::violation::Violation;

const BY_HAND: &str = ", by hand: the last line ends with `\\`";
const COMMENT: u8 = b'#';
const CONTINUATION: u8 = b'\\';
const NEWLINE: &[u8] = b"\n";
const OPTION: u8 = b'-';

#[derive(Debug)]
struct Document<'content> {
	ends_open: bool,
	part_list: Vec<Part<'content>>,
}

#[derive(Debug)]
struct Entry<'content> {
	key: Vec<u8>,
	line_list: Vec<Line<'content>>,
	number: u32,
}

#[derive(Clone, Copy, Debug)]
struct Misplaced {
	above: u32,
	number: u32,
}

#[derive(Debug)]
enum Part<'content> {
	Block(Vec<Entry<'content>>),
	Fixed(Line<'content>),
}

#[derive(Debug)]
struct Reader<'content> {
	block: Vec<Entry<'content>>,
	comment_list: Vec<Line<'content>>,
	continues: bool,
	is_requirement: bool,
	part_list: Vec<Part<'content>>,
}

impl Part<'_> {
	const fn is_empty_line(&self) -> bool {
		matches!(self, Self::Fixed(line) if line.body.trim_ascii().is_empty())
	}
}

impl<'content> Reader<'content> {
	fn end_block(&mut self) {
		if !self.block.is_empty() {
			self.part_list.push(Part::Block(self.block.split_off(0)));
		}
		self.part_list
			.extend(self.comment_list.drain(..).map(Part::Fixed));
	}

	fn is_before_first_entry(&self) -> bool {
		self.block.is_empty() && self.part_list.iter().all(Part::is_empty_line)
	}

	fn key(&self, body: &[u8]) -> Vec<u8> {
		if self.is_requirement {
			requirement_name(body)
		} else {
			body.to_vec()
		}
	}

	fn of(path: &Path, content: &'content [u8]) -> Document<'content> {
		let mut reader = Self {
			block: Vec::new(),
			comment_list: Vec::new(),
			continues: false,
			is_requirement: lists_requirements(path),
			part_list: Vec::new(),
		};
		for line in line_list(content) {
			reader.take(line);
		}
		reader.end_block();
		Document {
			ends_open: reader.continues,
			part_list: reader.part_list,
		}
	}

	fn take(&mut self, line: Line<'content>) {
		let text = line.body.trim_ascii();
		let goes_on = line.body.last() == Some(&CONTINUATION);
		let first = text.first().copied();
		if self.continues {
			self.continues = goes_on;
			match self.block.last_mut() {
				Some(entry) => entry.line_list.push(line),
				None => self.part_list.push(Part::Fixed(line)),
			}
		} else if first.is_none() {
			self.end_block();
			self.part_list.push(Part::Fixed(line));
		} else if self.is_requirement && first == Some(OPTION) {
			self.end_block();
			self.part_list.push(Part::Fixed(line));
			self.continues = goes_on;
		} else if first == Some(COMMENT) {
			self.take_comment(line);
		} else {
			self.continues = goes_on;
			if !self.is_requirement && self.is_before_first_entry() {
				self.end_block();
			}
			let key = self.key(line.body);
			let mut entry_list = self.comment_list.split_off(0);
			entry_list.push(line);
			self.block.push(Entry {
				key,
				line_list: entry_list,
				number: line.number,
			});
		}
	}

	fn take_comment(&mut self, line: Line<'content>) {
		let is_indented = line.body.first().is_some_and(u8::is_ascii_whitespace);
		match self.block.last_mut() {
			Some(entry) if is_indented && self.comment_list.is_empty() => {
				entry.line_list.push(line);
			}
			_ => self.comment_list.push(line),
		}
	}
}

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	let (_, text) = split_mark(content);
	let document = Reader::of(path, text);
	let advice = if document.ends_open { BY_HAND } else { "" };
	document
		.part_list
		.iter()
		.filter_map(|part| match part {
			Part::Block(entry_list) => first_misplaced(entry_list),
			Part::Fixed(_) => None,
		})
		.map(|misplaced| {
			Violation::on_line(
				misplaced.number,
				format!(
					"not sorted: it belongs above line {above}{advice}",
					above = misplaced.above
				),
			)
		})
		.collect()
}

pub(crate) fn repair(path: &Path, content: &[u8]) -> Option<Vec<u8>> {
	let (mark, text) = split_mark(content);
	let document = Reader::of(path, text);
	if document.ends_open {
		return None;
	}
	let newline = line_list(text)
		.map(|line| line.terminator)
		.find(|terminator| !terminator.is_empty())
		.unwrap_or(NEWLINE);
	let mut line_order: Vec<Line<'_>> = Vec::new();
	let mut is_moved = false;
	for part in document.part_list {
		match part {
			Part::Block(mut entry_list) => {
				is_moved |= first_misplaced(&entry_list).is_some();
				entry_list.sort_by(|left, right| left.key.cmp(&right.key));
				line_order.extend(entry_list.into_iter().flat_map(|entry| entry.line_list));
			}
			Part::Fixed(line) => line_order.push(line),
		}
	}
	is_moved.then(|| [mark, &written(&line_order, newline)].concat())
}

fn first_misplaced(entry_list: &[Entry<'_>]) -> Option<Misplaced> {
	entry_list.windows(2).find_map(|pair| {
		let [before, after] = pair else {
			return None;
		};
		(after.key < before.key).then_some(Misplaced {
			above: before.number,
			number: after.number,
		})
	})
}

fn written(line_order: &[Line<'_>], newline: &[u8]) -> Vec<u8> {
	let ends_open = line_order.iter().any(|line| line.terminator.is_empty());
	let last = line_order.len().saturating_sub(1);
	let mut written = Vec::new();
	for (position, line) in line_order.iter().enumerate() {
		written.extend_from_slice(line.body);
		if position == last && ends_open {
			continue;
		}
		written.extend_from_slice(if line.terminator.is_empty() {
			newline
		} else {
			line.terminator
		});
	}
	written
}
