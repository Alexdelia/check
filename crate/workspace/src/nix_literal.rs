use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::nix_base::NixResolver;
use crate::nix_binding::NixBinding;
use crate::nix_expression::expression_length;
use crate::nix_root::{NixLiteral, added_tail, interpolated_tail, reads};

const BLOCK_COMMENT_END: &[u8] = b"*/";
const BLOCK_COMMENT_START: &[u8] = b"/*";
const JOINING_LIST: [&[u8]; 5] = [
	b"append",
	b"concatMapStringsSep",
	b"concatStrings",
	b"concatStringsSep",
	b"joinPathSegments",
];
pub(crate) const INTERPOLATION_START: &[u8] = b"${";
pub(crate) const SLASH: u8 = b'/';

#[derive(Clone, Copy, Debug)]
enum Region {
	Code,
	IndentedText,
	Text,
}

#[derive(Debug)]
struct Scan<'text, 'shared> {
	group_list: Vec<&'text [u8]>,
	is_read: bool,
	literal_list: Vec<NixLiteral>,
	region_list: Vec<Region>,
	resolver: NixResolver<'shared>,
	rest: &'text [u8],
}

impl<'text> Scan<'text, '_> {
	fn add_sum(&mut self, base: &[u8], after: &[u8]) {
		if let Some(tail) = added_tail(after) {
			let resolved = self.resolver.resolved(base, 0);
			self.literal_list
				.extend(NixLiteral::joined(&resolved, tail, self.is_read));
		}
	}

	fn add_word(&mut self, word: &'text [u8], after: &[u8]) {
		let name = word
			.strip_suffix(b"+")
			.filter(|name| !name.contains(&SLASH));
		match name {
			Some(base) if !base.is_empty() && !base.ends_with(b"+") => {
				self.add_sum(base, &[b"+", after].concat());
			}
			Some(_) => {}
			None if word.is_empty() => {}
			None => self.add_sum(word, after),
		}
		let last = word.rsplit(|byte| *byte == b'.').next().unwrap_or(word);
		if JOINING_LIST.contains(&last)
			&& let Some(argument) = after.get(..expression_length(after, b";,"))
			&& self.resolver.names_place(argument, 0)
		{
			self.literal_list.push(NixLiteral::whole());
		}
		if word.first().is_some_and(u8::is_ascii_alphabetic) {
			self.is_read = reads(word, after);
		}
	}

	fn close_group(&mut self, after: &[u8]) {
		let Some(opened) = self.group_list.pop() else {
			return;
		};
		let length = opened.len().saturating_sub(after.len());
		let group = opened.get(..length).unwrap_or_default();
		self.add_sum(group, after);
	}

	fn code(&mut self) -> usize {
		match self.rest {
			[b'#', ..] => line_length(self.rest),
			[b'/', b'*', ..] => block_comment_length(self.rest),
			[b'"', ..] => {
				self.group_list.push(self.rest);
				self.enter(Region::Text, 1)
			}
			[b'\'', b'\'', ..] => self.enter(Region::IndentedText, 2),
			[b'$', b'{', ..] => self.enter(Region::Code, 2),
			[b'(', ..] => {
				self.group_list.push(self.rest);
				1
			}
			[b')', after @ ..] => {
				self.close_group(after);
				1
			}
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

	fn interpolate(&mut self, text: &[u8]) {
		let inside = text.get(INTERPOLATION_START.len()..).unwrap_or_default();
		let length = expression_length(inside, b"}");
		let (base, rest) = inside.split_at_checked(length).unwrap_or((inside, &[]));
		if let Some(tail) = interpolated_tail(rest.get(1..).unwrap_or_default()) {
			let resolved = self.resolver.resolved(base, 0);
			self.literal_list
				.extend(NixLiteral::joined(&resolved, tail, self.is_read));
		}
	}

	fn leave(&mut self, length: usize) -> usize {
		let _: Option<Region> = self.region_list.pop();
		length
	}

	fn plain_text(&mut self, end: u8) -> usize {
		match self.rest {
			[b'$', b'{', ..] => {
				self.interpolate(self.rest);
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
			[b'"', after @ ..] => {
				self.close_group(after);
				self.leave(1)
			}
			_ => self.plain_text(b'"'),
		}
	}

	fn word(&mut self) -> usize {
		let length = word_length(self.rest);
		let (word, after) = self.rest.split_at_checked(length).unwrap_or_default();
		self.add_word(word, after);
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

pub(crate) fn block_comment_length(text: &[u8]) -> usize {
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

pub(crate) fn line_length(text: &[u8]) -> usize {
	text.iter()
		.position(|byte| matches!(byte, b'\n' | b'\r'))
		.unwrap_or(text.len())
}

pub(crate) fn nix_literal_list(text: &[u8], shared: &NixBinding) -> Vec<NixLiteral> {
	let mut scan = Scan {
		group_list: Vec::new(),
		is_read: false,
		literal_list: Vec::new(),
		region_list: Vec::new(),
		resolver: NixResolver::of(text, shared),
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

pub(crate) fn path_of(text: &[u8]) -> PathBuf {
	PathBuf::from(OsStr::from_bytes(text))
}
