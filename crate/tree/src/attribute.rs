use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::attribute_answer::AttributeQuestion;
use crate::{Git, GitError, Tree, is_in_version_store};

const ATTRIBUTE_LIST: [&str; 4] = ["diff", "filter", "text", ENCODING];
const ENCODING: &str = "working-tree-encoding";
const ENDING_LIST: [&str; 2] = ["eol", "text"];
const OWN_ENCODING_LIST: [&[u8]; 2] = [b"UTF-8", b"UTF8"];
const SET: &[u8] = b"set";
const UNSET: &[u8] = b"unset";
const UNSPECIFIED: &[u8] = b"unspecified";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ByteRule {
	Binary,
	Encoded,
	Exact,
	VersionStore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndingRule {
	CarriageReturnNewline,
	Newline,
}

impl ByteRule {
	fn of(diff: &[u8], filter: &[u8], text: &[u8], encoding: &[u8]) -> Option<Self> {
		if is_encoded(encoding) {
			return Some(Self::Encoded);
		}
		if text != UNSET {
			return None;
		}
		let is_filtered = ![UNSET, UNSPECIFIED].contains(&filter);
		Some(if diff == UNSET || is_filtered {
			Self::Binary
		} else {
			Self::Exact
		})
	}
}

impl EndingRule {
	fn of(ending: &[u8], text: &[u8]) -> Option<Self> {
		match ending {
			_ if text == UNSET => None,
			b"crlf" => Some(Self::CarriageReturnNewline),
			b"lf" => Some(Self::Newline),
			_ => None,
		}
	}
}

pub(crate) fn byte_rule_map(
	git: &Git<'_>,
	tree: Option<&Tree>,
	path_list: &[&Path],
) -> Result<BTreeMap<PathBuf, ByteRule>, GitError> {
	let (store_list, asked_list): (Vec<&Path>, Vec<&Path>) =
		path_list.iter().partition(|path| is_in_version_store(path));
	let answer_list = AttributeQuestion {
		attribute_list: &ATTRIBUTE_LIST,
		git,
		path_list: &asked_list,
		tree,
	}
	.answer()?;
	Ok(asked_list
		.iter()
		.zip(&answer_list)
		.filter_map(|(path, answer)| {
			let [diff, filter, text, encoding] = answer.as_slice() else {
				return None;
			};
			Some((
				path.to_path_buf(),
				ByteRule::of(diff, filter, text, encoding)?,
			))
		})
		.chain(
			store_list
				.into_iter()
				.map(|path| (path.to_path_buf(), ByteRule::VersionStore)),
		)
		.collect())
}

pub fn ending_rule_map(
	git: &Git<'_>,
	tree: Option<&Tree>,
	path_list: &[&Path],
) -> Result<BTreeMap<PathBuf, EndingRule>, GitError> {
	let answer_list = AttributeQuestion {
		attribute_list: &ENDING_LIST,
		git,
		path_list,
		tree,
	}
	.answer()?;
	Ok(path_list
		.iter()
		.zip(&answer_list)
		.filter_map(|(path, answer)| {
			let [ending, text] = answer.as_slice() else {
				return None;
			};
			Some((path.to_path_buf(), EndingRule::of(ending, text)?))
		})
		.collect())
}

fn is_encoded(encoding: &[u8]) -> bool {
	![SET, UNSET, UNSPECIFIED].contains(&encoding)
		&& !OWN_ENCODING_LIST
			.iter()
			.any(|own| own.eq_ignore_ascii_case(encoding))
}
