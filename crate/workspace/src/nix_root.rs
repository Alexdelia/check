use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::nix_literal::{INTERPOLATION_START, SLASH, word_length};

const ADDITION: &[u8] = b"+";
const INTERPOLATION_END: &[u8] = b"}";
const ROOT_NAME_LIST: [&[u8]; 4] = [
	b"inputs.self",
	b"inputs.self.outPath",
	b"self",
	b"self.outPath",
];
const TEXT_FUNCTION_LIST: [&[u8]; 2] = [b"builtins.toString", b"toString"];
const TEXT_SIGN_LIST: [&[u8]; 2] = [b"\"", b"''"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NixLiteral {
	pub is_from_root: bool,
	pub path: PathBuf,
}

impl NixLiteral {
	pub(crate) fn local(literal: &[u8]) -> Self {
		Self {
			is_from_root: false,
			path: PathBuf::from(OsStr::from_bytes(literal)),
		}
	}

	fn of(base: &[u8], tail: &[u8]) -> Option<Self> {
		if ROOT_NAME_LIST.contains(&base) {
			let inner = tail.strip_prefix(&[SLASH]).unwrap_or(tail);
			return Some(Self {
				is_from_root: true,
				..Self::local(inner)
			});
		}
		(base.contains(&SLASH) && !base.starts_with(&[SLASH]))
			.then(|| Self::local(&[base, tail].concat()))
	}
}

pub(crate) fn added_literal(word: &[u8], after: &[u8]) -> Option<NixLiteral> {
	let (base, text) = match word.strip_suffix(ADDITION) {
		Some(base) if !base.contains(&SLASH) => (base, after),
		_ => (word, after.trim_ascii_start().strip_prefix(ADDITION)?),
	};
	let start = text.trim_ascii_start();
	let (sign, inside) = TEXT_SIGN_LIST
		.iter()
		.find_map(|sign| Some((*sign, start.strip_prefix(*sign)?)))?;
	let (tail, rest) = tail(inside)?;
	let is_whole = rest
		.strip_prefix(sign)
		.is_some_and(|end| !end.trim_ascii_start().starts_with(ADDITION));
	NixLiteral::of(base, if is_whole { tail } else { folder_of(tail) })
}

fn folder_of(tail: &[u8]) -> &[u8] {
	tail.iter()
		.rposition(|byte| *byte == SLASH)
		.and_then(|last| tail.get(..=last))
		.unwrap_or(tail)
}

pub(crate) fn interpolated_literal(text: &[u8]) -> Option<NixLiteral> {
	let inside = text.strip_prefix(INTERPOLATION_START)?.trim_ascii_start();
	let value = TEXT_FUNCTION_LIST
		.iter()
		.find_map(|function| inside.strip_prefix(*function))
		.map_or(inside, <[u8]>::trim_ascii_start);
	let (base, after) = value.split_at_checked(word_length(value))?;
	let outside = after.trim_ascii_start().strip_prefix(INTERPOLATION_END)?;
	let (tail, rest) = tail(outside)?;
	NixLiteral::of(
		base,
		if rest.starts_with(INTERPOLATION_START) {
			folder_of(tail)
		} else {
			tail
		},
	)
}

fn tail(text: &[u8]) -> Option<(&[u8], &[u8])> {
	text.starts_with(&[SLASH])
		.then(|| text.split_at_checked(word_length(text)))
		.flatten()
}
