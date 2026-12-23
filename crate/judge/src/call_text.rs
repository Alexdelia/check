use std::path::Path;

use crate::argv::Word;
use crate::shell_quote::shell_quoted;

const SHOWN_FILE_COUNT: usize = 10;

pub(crate) fn call_text(
	word_list: &[Word],
	folder: Option<&Path>,
	output: &str,
	remark: Option<&str>,
) -> String {
	let command = format!("$ {line}", line = command_line(word_list));
	let place = folder.map(|path| format!("in {folder}", folder = shell_quoted(path.as_os_str())));
	[
		Some(command.as_str()),
		place.as_deref(),
		Some(output),
		remark,
	]
	.into_iter()
	.flatten()
	.filter(|part| !part.is_empty())
	.collect::<Vec<_>>()
	.join("\n")
}

fn command_line(word_list: &[Word]) -> String {
	word_list
		.chunk_by(|left, right| is_file(left) && is_file(right))
		.flat_map(shown_group)
		.collect::<Vec<_>>()
		.join(" ")
}

const fn is_file(word: &Word) -> bool {
	matches!(word, Word::File(_))
}

fn shown_group(group: &[Word]) -> Vec<String> {
	let hidden = group.len().saturating_sub(SHOWN_FILE_COUNT);
	group
		.iter()
		.take(SHOWN_FILE_COUNT)
		.map(|word| shell_quoted(word.text()))
		.chain((hidden > 0).then(|| format!("(+{hidden} files)")))
		.collect()
}
