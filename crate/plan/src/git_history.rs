use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use tree::Entry;

use crate::check_survey::CheckSurvey;
use crate::recipe_file::{Runner, command_text};
use crate::tool::Tool;

const WORD: &str = "git";

fn holds_word(text: &[u8], wanted: &str) -> bool {
	text.split(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_')
		.any(|word| word == wanted.as_bytes())
}

fn names(tool: &Tool<'_>, wanted: &str) -> bool {
	tool.argument_list
		.iter()
		.chain(&tool.program_list)
		.any(|text| holds_word(text.as_bytes(), wanted))
}

pub(crate) fn read_history<'path>(
	survey: &CheckSurvey<'_>,
	named_list: impl Iterator<Item = &'path PathBuf>,
) -> io::Result<Option<String>> {
	survey
		.survey
		.view
		.git
		.filter(|_| reads_history(survey, named_list))
		.map(|git| survey.survey.history(git))
		.transpose()
}

pub(crate) fn reads_history<'path>(
	survey: &CheckSurvey<'_>,
	named_list: impl Iterator<Item = &'path PathBuf>,
) -> bool {
	survey
		.tool
		.as_ref()
		.filter(|_| survey.check.preset.is_none() && !survey.is_file_unit())
		.is_some_and(|tool| names(tool, WORD) || is_named_in_script(survey, tool, named_list))
}

fn is_named_in_script<'path>(
	survey: &CheckSurvey<'_>,
	tool: &Tool<'_>,
	named_list: impl Iterator<Item = &'path PathBuf>,
) -> bool {
	let position_set: BTreeSet<usize> = named_list
		.filter_map(|path| survey.survey.position(path))
		.chain(recipe_list(survey, tool))
		.collect();
	let linked_list = position_set
		.iter()
		.flat_map(|position| survey.link.path_list(*position))
		.filter_map(|path| survey.survey.position(path));
	let script_list: Vec<(&Path, &Entry)> = position_set
		.iter()
		.copied()
		.chain(linked_list)
		.filter_map(|position| survey.file(position))
		.map(|file| (file.path, file.entry))
		.collect();
	survey
		.survey
		.content_list(&script_list)
		.into_iter()
		.zip(&script_list)
		.filter_map(|(content, (path, _))| Some(command_text(path, content.ok()?)))
		.any(|text| holds_word(&text, WORD))
}

fn recipe_list(survey: &CheckSurvey<'_>, tool: &Tool<'_>) -> Vec<usize> {
	let runner_list = Runner::named_list(|word| names(tool, word));
	if runner_list.is_empty() {
		return Vec::new();
	}
	survey
		.survey
		.file_list
		.iter()
		.enumerate()
		.filter(|(_, file)| runner_list.iter().any(|runner| runner.reads(file.path)))
		.map(|(position, _)| position)
		.collect()
}
