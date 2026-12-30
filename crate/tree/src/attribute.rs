use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use capture::Call;
use tempfile::TempDir;

use crate::git_env::with_index;
use crate::record::{path_of, path_record};
use crate::{Entry, Git, GitError, Tree, is_in_version_store};

const ANSWER_LENGTH: usize = 3;
const ATTRIBUTE_LIST: [&str; 4] = ["diff", "filter", "text", ENCODING];
pub(crate) const ATTRIBUTE_FILE: &str = ".gitattributes";
const ENCODING: &str = "working-tree-encoding";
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

pub(crate) fn byte_rule_map(
	git: &Git<'_>,
	tree: Option<&Tree>,
	path_list: &[&Path],
) -> Result<BTreeMap<PathBuf, ByteRule>, GitError> {
	let (store_list, asked_list): (Vec<&Path>, Vec<&Path>) =
		path_list.iter().partition(|path| is_in_version_store(path));
	let mut rule_map = if asked_list.is_empty() {
		BTreeMap::new()
	} else {
		attribute_rule_map(git, tree, &asked_list)?
	};
	rule_map.extend(
		store_list
			.into_iter()
			.map(|path| (path.to_path_buf(), ByteRule::VersionStore)),
	);
	Ok(rule_map)
}

fn attribute_rule_map(
	git: &Git<'_>,
	tree: Option<&Tree>,
	path_list: &[&Path],
) -> Result<BTreeMap<PathBuf, ByteRule>, GitError> {
	let Some(judged) = tree else {
		let call = git.steady_call(&question(&["check-attr", "-z", "--stdin"]));
		return answered(git, call, path_list);
	};
	let scratch = TempDir::new().map_err(|error| GitError::file(git.git_dir(), error))?;
	let index = scratch.path().join("index");
	fill(git, &index, judged)?;
	let call = git.steady_call(&question(&["check-attr", "--cached", "-z", "--stdin"]));
	answered(git, with_index(call, Some(&index)), path_list)
}

fn answered(
	git: &Git<'_>,
	call: Call,
	path_list: &[&Path],
) -> Result<BTreeMap<PathBuf, ByteRule>, GitError> {
	let input: Vec<u8> = path_list
		.iter()
		.flat_map(|path| path_record(path))
		.collect();
	let asked = call.with_stdin(input);
	let output = git.passed(&asked)?.stdout;
	let field_list: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
	let mut answer_list = field_list.as_chunks::<ANSWER_LENGTH>().0.iter();
	let mut rule_map = BTreeMap::new();
	for _ in path_list {
		let (
			Some(&[path, _, diff]),
			Some(&[_, _, filter]),
			Some(&[_, _, text]),
			Some(&[_, _, encoding]),
		) = (
			answer_list.next(),
			answer_list.next(),
			answer_list.next(),
			answer_list.next(),
		)
		else {
			return Err(GitError::output(&asked));
		};
		if let Some(rule) = ByteRule::of(diff, filter, text, encoding) {
			let _: Option<ByteRule> = rule_map.insert(path_of(path), rule);
		}
	}
	Ok(rule_map)
}

fn fill(git: &Git<'_>, index: &Path, tree: &Tree) -> Result<(), GitError> {
	let input: Vec<u8> = tree
		.iter()
		.filter(|(path, entry)| {
			entry.kind.is_regular() && path.file_name() == Some(OsStr::new(ATTRIBUTE_FILE))
		})
		.flat_map(|(path, entry)| index_record(path, entry))
		.collect();
	if input.is_empty() {
		return Ok(());
	}
	let call = git.steady_call(&["update-index", "-z", "--index-info"]);
	git.passed(&with_index(call, Some(index)).with_stdin(input))
		.map(drop)
}

fn index_record(path: &Path, entry: &Entry) -> Vec<u8> {
	format!("100644 {id} 0\t", id = entry.id)
		.into_bytes()
		.into_iter()
		.chain(path_record(path))
		.collect()
}

fn is_encoded(encoding: &[u8]) -> bool {
	![SET, UNSET, UNSPECIFIED].contains(&encoding)
		&& !OWN_ENCODING_LIST
			.iter()
			.any(|own| own.eq_ignore_ascii_case(encoding))
}

fn question<'word>(start: &[&'word str]) -> Vec<&'word str> {
	[start, ATTRIBUTE_LIST.as_slice()].concat()
}
