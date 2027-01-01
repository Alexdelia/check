use std::path::Path;

use capture::Captured;
use finding::plain_text;

use crate::ShellError;
use crate::environment_word::NOT_WRITTEN_EXIT;

const ERROR_MARK: &str = "error: ";
const ERROR_WORD: &str = "error";
const SEPARATOR: &str = "--";

pub(crate) fn command_error(captured: &Captured, word_list: &[String], root: &Path) -> ShellError {
	let name = command_name(word_list);
	let output = plain_text(captured.output_text().as_bytes());
	let message = match captured.code {
		Some(0_i32) => format!("{name} ended without starting the program it was given"),
		Some(code) if code == i32::from(NOT_WRITTEN_EXIT) => told_reason(&output, root)
			.unwrap_or_else(|| "the environment cannot be written to the cache folder".to_owned()),
		Some(code) => {
			told_reason(&output, root).unwrap_or_else(|| format!("{name} failed with code {code}"))
		}
		None => format!("{name} was stopped by a signal"),
	};
	ShellError {
		output,
		..ShellError::new(&message)
	}
}

#[must_use]
pub fn command_name(word_list: &[String]) -> String {
	word_list
		.iter()
		.map(String::as_str)
		.filter(|word| *word != SEPARATOR)
		.collect::<Vec<_>>()
		.join(" ")
}

fn told_reason(output: &str, root: &Path) -> Option<String> {
	let line_list = || {
		output
			.lines()
			.map(str::trim)
			.filter(|line| !line.is_empty())
	};
	let reason = line_list()
		.find(|line| line.to_lowercase().contains(ERROR_WORD))
		.or_else(|| line_list().next_back())?;
	Some(told_line(reason, root))
}

#[must_use]
pub fn told_line(line: &str, root: &Path) -> String {
	let folder = format!("{root}/", root = root.display());
	line.split_at_checked(ERROR_MARK.len())
		.filter(|(word, _)| word.eq_ignore_ascii_case(ERROR_MARK))
		.map_or(line, |(_, rest)| rest)
		.replace(&folder, "")
}
