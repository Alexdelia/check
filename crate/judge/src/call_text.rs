use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::argv::Word;
use crate::shell_quote::shell_quoted;

const SHOWN_FILE_COUNT: usize = 10;

#[derive(Clone, Copy, Debug)]
pub(crate) struct CallText<'call> {
	pub copied_list: &'call [PathBuf],
	pub folder: Option<&'call Path>,
	pub output: &'call str,
	pub remark: Option<&'call str>,
	pub word_list: &'call [Word],
}

impl CallText<'_> {
	pub(crate) fn text(self) -> String {
		let command = format!("$ {line}", line = command_line(self.word_list));
		let place = self
			.folder
			.map(|path| format!("in {folder}", folder = shell_quoted(path.as_os_str())));
		let copied = (!self.copied_list.is_empty()).then(|| {
			let name_list: Vec<&OsStr> = self
				.copied_list
				.iter()
				.map(|path| path.as_os_str())
				.collect();
			format!(
				"on a copy of {list}",
				list = shown_list(&name_list).join(" ")
			)
		});
		[
			Some(command.as_str()),
			place.as_deref(),
			copied.as_deref(),
			Some(self.output),
			self.remark,
		]
		.into_iter()
		.flatten()
		.filter(|part| !part.is_empty())
		.collect::<Vec<_>>()
		.join("\n")
	}
}

fn command_line(word_list: &[Word]) -> String {
	word_list
		.chunk_by(|left, right| is_file(left) && is_file(right))
		.flat_map(|group| {
			let name_list: Vec<&OsStr> = group.iter().map(Word::text).collect();
			shown_list(&name_list)
		})
		.collect::<Vec<_>>()
		.join(" ")
}

const fn is_file(word: &Word) -> bool {
	matches!(word, Word::File(_))
}

fn shown_list(name_list: &[&OsStr]) -> Vec<String> {
	let hidden = name_list.len().saturating_sub(SHOWN_FILE_COUNT);
	name_list
		.iter()
		.take(SHOWN_FILE_COUNT)
		.map(|name| shell_quoted(name))
		.chain((hidden > 0).then(|| format!("(+{hidden} files)")))
		.collect()
}
