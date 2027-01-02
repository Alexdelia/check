use std::ffi::OsStr;
use std::path::Path;

use capture::Call;
use tempfile::TempDir;

use crate::git_env::with_index;
use crate::record::{entry_record, path_record};
use crate::{Git, GitError, Tree};

const ANSWER_LENGTH: usize = 3;
pub(crate) const ATTRIBUTE_FILE: &str = ".gitattributes";

#[derive(Clone, Copy, Debug)]
pub(crate) struct AttributeQuestion<'ask> {
	pub attribute_list: &'ask [&'ask str],
	pub git: &'ask Git<'ask>,
	pub path_list: &'ask [&'ask Path],
	pub tree: Option<&'ask Tree>,
}

impl AttributeQuestion<'_> {
	pub(crate) fn answer(self) -> Result<Vec<Vec<Vec<u8>>>, GitError> {
		if self.path_list.is_empty() {
			return Ok(Vec::new());
		}
		let Some(judged) = self.tree else {
			return self.answered(self.git.steady_call(&self.word_list(&[
				"check-attr",
				"-z",
				"--stdin",
			])));
		};
		let scratch = TempDir::new().map_err(|error| GitError::file(self.git.git_dir(), error))?;
		let index = scratch.path().join("index");
		self.fill(&index, judged)?;
		let call =
			self.git
				.steady_call(&self.word_list(&["check-attr", "--cached", "-z", "--stdin"]));
		self.answered(with_index(call, Some(&index)))
	}

	fn answered(self, call: Call) -> Result<Vec<Vec<Vec<u8>>>, GitError> {
		let input: Vec<u8> = self
			.path_list
			.iter()
			.flat_map(|path| path_record(path))
			.collect();
		let asked = call.with_stdin(input);
		let output = self.git.passed(&asked)?.stdout;
		let field_list: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
		let value_list: Vec<Vec<u8>> = field_list
			.as_chunks::<ANSWER_LENGTH>()
			.0
			.iter()
			.map(|&[_, _, value]| value.to_vec())
			.collect();
		let answer_list: Vec<Vec<Vec<u8>>> = value_list
			.chunks(self.attribute_list.len().max(1))
			.map(<[Vec<u8>]>::to_vec)
			.collect();
		let is_whole = answer_list.len() == self.path_list.len()
			&& answer_list
				.iter()
				.all(|answer| answer.len() == self.attribute_list.len());
		if is_whole {
			Ok(answer_list)
		} else {
			Err(GitError::output(&asked))
		}
	}

	fn fill(self, index: &Path, tree: &Tree) -> Result<(), GitError> {
		let input: Vec<u8> = tree
			.iter()
			.filter(|(path, entry)| {
				entry.kind.is_regular() && path.file_name() == Some(OsStr::new(ATTRIBUTE_FILE))
			})
			.flat_map(|(path, entry)| entry_record(path, entry))
			.collect();
		if input.is_empty() {
			return Ok(());
		}
		let call = self
			.git
			.steady_call(&["update-index", "-z", "--index-info"]);
		self.git
			.passed(&with_index(call, Some(index)).with_stdin(input))
			.map(drop)
	}

	fn word_list<'word>(&'word self, start: &[&'word str]) -> Vec<&'word str> {
		[start, self.attribute_list].concat()
	}
}
