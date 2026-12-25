use crate::nix_root::{NixLiteral, added_literal, interpolated_literal};

const BLOCK_COMMENT_END: &[u8] = b"*/";
const BLOCK_COMMENT_START: &[u8] = b"/*";
pub(crate) const INTERPOLATION_START: &[u8] = b"${";
pub(crate) const SLASH: u8 = b'/';

#[derive(Clone, Copy, Debug)]
enum Region {
	Code,
	IndentedText,
	Text,
}

#[derive(Debug)]
struct Scan<'text> {
	literal_list: Vec<NixLiteral>,
	region_list: Vec<Region>,
	rest: &'text [u8],
}

impl Scan<'_> {
	fn code(&mut self) -> usize {
		match self.rest {
			[b'#', ..] => line_length(self.rest),
			[b'/', b'*', ..] => block_comment_length(self.rest),
			[b'"', ..] => self.enter(Region::Text, 1),
			[b'\'', b'\'', ..] => self.enter(Region::IndentedText, 2),
			[b'$', b'{', ..] => self.enter(Region::Code, 2),
			[b'{', ..] => self.enter(Region::Code, 1),
			[b'}', ..] => self.leave(1),
			_ => self.word(),
		}
	}

	fn enter(&mut self, region: Region, length: usize) -> usize {
		self.region_list.push(region);
		length
	}

	fn indented_text(&mut self) -> usize {
		match self.rest {
			[b'\'', b'\'', b'\\', ..] => 4,
			[b'\'', b'\'', b'\'' | b'$', ..] => 3,
			[b'\'', b'\'', ..] => self.leave(2),
			_ => self.plain_text(b'\''),
		}
	}

	fn leave(&mut self, length: usize) -> usize {
		let _: Option<Region> = self.region_list.pop();
		length
	}

	fn plain_text(&mut self, end: u8) -> usize {
		match self.rest {
			[b'$', b'{', ..] => {
				self.literal_list.extend(interpolated_literal(self.rest));
				self.enter(Region::Code, 2)
			}
			[b'$', next, ..] if *next != end && *next != b'\\' => 2,
			_ => 1,
		}
	}

	fn step(&mut self) {
		let length = match self.region_list.last() {
			None | Some(Region::Code) => self.code(),
			Some(Region::IndentedText) => self.indented_text(),
			Some(Region::Text) => self.text(),
		};
		self.rest = self.rest.get(length..).unwrap_or_default();
	}

	fn text(&mut self) -> usize {
		match self.rest {
			[b'\\', ..] => 2,
			[b'"', ..] => self.leave(1),
			_ => self.plain_text(b'"'),
		}
	}

	fn word(&mut self) -> usize {
		let length = word_length(self.rest);
		let (word, after) = self.rest.split_at_checked(length).unwrap_or_default();
		self.literal_list.extend(added_literal(word, after));
		match word.iter().rposition(|byte| *byte == SLASH) {
			None => {
				let prime_count = after.iter().take_while(|byte| **byte == b'\'').count();
				let suffix = if word.is_empty() { 0 } else { prime_count };
				length.saturating_add(suffix).max(1)
			}
			Some(last_slash) => {
				let literal = if after.starts_with(INTERPOLATION_START) {
					word.get(..=last_slash).unwrap_or(word)
				} else {
					word
				};
				if !literal.starts_with(&[SLASH]) {
					self.literal_list.push(NixLiteral::local(literal));
				}
				length
			}
		}
	}
}

fn block_comment_length(text: &[u8]) -> usize {
	let start = BLOCK_COMMENT_START.len();
	text.get(start..)
		.unwrap_or_default()
		.windows(BLOCK_COMMENT_END.len())
		.position(|pair| pair == BLOCK_COMMENT_END)
		.map_or(text.len(), |position| {
			position
				.saturating_add(start)
				.saturating_add(BLOCK_COMMENT_END.len())
		})
}

const fn is_word_byte(byte: u8) -> bool {
	byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'+' | SLASH)
}

fn line_length(text: &[u8]) -> usize {
	text.iter()
		.position(|byte| matches!(byte, b'\n' | b'\r'))
		.unwrap_or(text.len())
}

pub(crate) fn nix_literal_list(text: &[u8]) -> Vec<NixLiteral> {
	let mut scan = Scan {
		literal_list: Vec::new(),
		region_list: Vec::new(),
		rest: text,
	};
	while !scan.rest.is_empty() {
		scan.step();
	}
	scan.literal_list
}

pub(crate) fn word_length(text: &[u8]) -> usize {
	let end = text
		.iter()
		.position(|byte| !is_word_byte(*byte))
		.unwrap_or(text.len());
	text.windows(BLOCK_COMMENT_START.len())
		.take(end)
		.position(|pair| pair == BLOCK_COMMENT_START)
		.unwrap_or(end)
}
