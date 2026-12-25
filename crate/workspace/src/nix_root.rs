use std::path::PathBuf;

use crate::nix_base::NixBase;
use crate::nix_literal::{INTERPOLATION_START, SLASH, path_of, word_length};

const ADDITION: &[u8] = b"+";
const LIST_ADDITION: &[u8] = b"++";
const PACKAGE_FOLDER_LIST: [&[u8]; 8] = [
	b"bin",
	b"etc",
	b"include",
	b"lib",
	b"libexec",
	b"nix-support",
	b"sbin",
	b"share",
];
const READER_LIST: [&[u8]; 10] = [
	b"callPackage",
	b"hashFile",
	b"import",
	b"importJSON",
	b"importTOML",
	b"pathExists",
	b"readDir",
	b"readFile",
	b"readFileType",
	b"scopedImport",
];
const READING_NAME_LIST: [&[u8]; 7] = [
	b"file",
	b"lockFile",
	b"path",
	b"root",
	b"source",
	b"sourceFile",
	b"src",
];
const TEXT_SIGN_LIST: [&[u8]; 2] = [b"\"", b"''"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NixLiteral {
	pub is_from_root: bool,
	pub is_joined: bool,
	pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Tail<'text> {
	Path(&'text [u8]),
	Unknown,
}

impl Tail<'_> {
	fn is_of_a_package(self) -> bool {
		match self {
			Self::Path(path) => path
				.split(|byte| *byte == SLASH)
				.nth(1)
				.is_some_and(|name| PACKAGE_FOLDER_LIST.contains(&name)),
			Self::Unknown => false,
		}
	}

	fn is_path(self) -> bool {
		self != Self::Unknown
	}
}

impl NixLiteral {
	pub(crate) fn joined(base: &NixBase, tail: Tail<'_>, is_read: bool) -> Option<Self> {
		let inner = match tail {
			Tail::Path(path) => path_of(path.strip_prefix(&[SLASH]).unwrap_or(path)),
			Tail::Unknown => PathBuf::new(),
		};
		match base {
			NixBase::Folder(folder) => Some(Self {
				is_from_root: false,
				is_joined: true,
				path: folder.join(inner),
			}),
			NixBase::Root => Some(Self {
				is_from_root: true,
				is_joined: true,
				path: inner,
			}),
			NixBase::Argument => {
				(tail.is_path() && (is_read || !tail.is_of_a_package())).then(Self::whole)
			}
			NixBase::Derived => tail.is_path().then(Self::whole),
			NixBase::Vague => (tail.is_path() && is_read).then(Self::whole),
			NixBase::Foreign => None,
		}
	}

	pub(crate) fn local(literal: &[u8]) -> Self {
		Self {
			is_from_root: false,
			is_joined: false,
			path: path_of(literal),
		}
	}

	pub(crate) const fn whole() -> Self {
		Self {
			is_from_root: true,
			is_joined: true,
			path: PathBuf::new(),
		}
	}
}

pub(crate) fn added_tail(after: &[u8]) -> Option<Tail<'_>> {
	let trimmed = after.trim_ascii_start();
	if trimmed.starts_with(LIST_ADDITION) {
		return None;
	}
	let start = trimmed.strip_prefix(ADDITION)?.trim_ascii_start();
	let Some((sign, inside)) = TEXT_SIGN_LIST
		.iter()
		.find_map(|sign| Some((*sign, start.strip_prefix(*sign)?)))
	else {
		let (word, rest) = start.split_at_checked(word_length(start))?;
		return if word.starts_with(&[SLASH]) {
			Some(Tail::Path(whole_or_folder(word, ends_the_sum(rest))))
		} else {
			(!word.contains(&SLASH)).then_some(Tail::Unknown)
		};
	};
	if inside.starts_with(INTERPOLATION_START) {
		return Some(Tail::Unknown);
	}
	let (word, rest) = slash_word(inside)?;
	let is_whole = rest.strip_prefix(sign).is_some_and(ends_the_sum);
	Some(Tail::Path(whole_or_folder(word, is_whole)))
}

pub(crate) fn interpolated_tail(outside: &[u8]) -> Option<Tail<'_>> {
	if outside.starts_with(INTERPOLATION_START) {
		return Some(Tail::Unknown);
	}
	let (word, rest) = slash_word(outside)?;
	Some(Tail::Path(whole_or_folder(
		word,
		!rest.starts_with(INTERPOLATION_START),
	)))
}

fn ends_the_sum(rest: &[u8]) -> bool {
	let next = rest.trim_ascii_start();
	!next.starts_with(ADDITION) || next.starts_with(LIST_ADDITION)
}

pub(crate) fn reads(word: &[u8], after: &[u8]) -> bool {
	let name = word.rsplit(|byte| *byte == b'.').next().unwrap_or(word);
	READER_LIST.contains(&name)
		|| (READING_NAME_LIST.contains(&name) && after.trim_ascii_start().starts_with(b"="))
}

fn slash_word(text: &[u8]) -> Option<(&[u8], &[u8])> {
	text.starts_with(&[SLASH])
		.then(|| text.split_at_checked(word_length(text)))
		.flatten()
}

fn whole_or_folder(tail: &[u8], is_whole: bool) -> &[u8] {
	if is_whole {
		return tail;
	}
	tail.iter()
		.rposition(|byte| *byte == SLASH)
		.and_then(|last| tail.get(..=last))
		.unwrap_or(tail)
}
