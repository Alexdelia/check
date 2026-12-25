use std::io;
use std::path::{Path, PathBuf};

use tree::Entry;

use crate::check_survey::CheckSurvey;
use crate::tool::Tool;

const WORD: &[u8] = b"git";

fn holds_word(text: &[u8]) -> bool {
	text.split(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_')
		.any(|word| word == WORD)
}

fn names_git(tool: &Tool<'_>) -> bool {
	tool.argument_list
		.iter()
		.chain(&tool.program_list)
		.any(|text| holds_word(text.as_bytes()))
}

pub(crate) fn read_history<'path>(
	survey: &CheckSurvey<'_>,
	named_list: impl Iterator<Item = &'path PathBuf>,
) -> io::Result<Option<String>> {
	let Some(git) = survey.survey.view.git else {
		return Ok(None);
	};
	let Some(tool) = survey
		.tool
		.as_ref()
		.filter(|_| survey.check.preset.is_none() && !survey.is_file_unit())
	else {
		return Ok(None);
	};
	if names_git(tool) || is_named_in_script(survey, named_list) {
		survey.survey.history(git).map(Some)
	} else {
		Ok(None)
	}
}

fn is_named_in_script<'path>(
	survey: &CheckSurvey<'_>,
	named_list: impl Iterator<Item = &'path PathBuf>,
) -> bool {
	let position_list: Vec<usize> = named_list
		.filter_map(|path| survey.survey.position(path))
		.collect();
	let linked_list = position_list
		.iter()
		.flat_map(|position| survey.link.path_list(*position))
		.filter_map(|path| survey.survey.position(path));
	let script_list: Vec<(&Path, &Entry)> = position_list
		.iter()
		.copied()
		.chain(linked_list)
		.filter_map(|position| survey.file(position))
		.map(|file| (file.path, file.entry))
		.collect();
	survey
		.survey
		.content_list(&script_list)
		.iter()
		.flatten()
		.any(|content| holds_word(content))
}
