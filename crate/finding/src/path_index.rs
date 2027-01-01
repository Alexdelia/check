use std::cmp::Ordering;
use std::collections::HashSet;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::byte_text;
use crate::word_break::{is_slash, is_word_break, last_word};

#[derive(Debug)]
pub(crate) struct PathIndex {
	break_limit: usize,
	by_end: Vec<String>,
	last_word_set: HashSet<String>,
}

impl PathIndex {
	pub(crate) const fn break_limit(&self) -> usize {
		self.break_limit
	}

	pub(crate) fn end_iter<'index>(
		&'index self,
		end: &str,
	) -> impl Iterator<Item = &'index str> + use<'index> {
		let tail = format!("/{end}");
		let start = self
			.by_end
			.partition_point(|known| by_end(known, &tail).is_lt());
		self.by_end
			.get(start..)
			.unwrap_or_default()
			.iter()
			.take_while(move |known| known.ends_with(&tail))
			.map(String::as_str)
	}

	pub(crate) fn exact(&self, path: &str) -> Option<&str> {
		self.by_end
			.binary_search_by(|known| by_end(known, path))
			.ok()
			.and_then(|position| self.by_end.get(position))
			.map(String::as_str)
	}

	pub(crate) fn is_last_word(&self, word: &str) -> bool {
		self.last_word_set.contains(word)
	}

	pub(crate) fn new(path_list: Vec<PathBuf>) -> Self {
		let mut known_list: Vec<String> = path_list
			.into_iter()
			.map(|path| byte_text::decode(path.as_os_str().as_bytes()))
			.collect();
		known_list.sort_unstable_by(|left, right| by_end(left, right));
		Self {
			break_limit: known_list
				.iter()
				.map(|path| break_count(path))
				.max()
				.unwrap_or_default(),
			last_word_set: known_list
				.iter()
				.map(|path| last_word(path).to_owned())
				.filter(|word| !word.is_empty())
				.collect(),
			by_end: known_list,
		}
	}
}

pub(crate) fn break_count(path: &str) -> usize {
	path.chars()
		.filter(|character| is_word_break(*character) && !is_slash(*character))
		.count()
}

fn by_end(left: &str, right: &str) -> Ordering {
	left.bytes().rev().cmp(right.bytes().rev())
}
