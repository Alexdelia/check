use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::check_survey::CheckSurvey;
use crate::named_file::{named_under_root, value_list};
use crate::program_path::ProgramPath;
use crate::run_folder::RunFolder;

const SHELL_SIGN_LIST: [char; 9] = ['"', '&', '\'', '(', ')', ';', '<', '>', '|'];

pub(crate) fn named_path_set(
	survey: &CheckSurvey<'_>,
	program_path: &ProgramPath,
) -> BTreeSet<PathBuf> {
	let Some(tool) = &survey.tool else {
		return BTreeSet::new();
	};
	let root = survey.survey.view.worktree;
	let run_folder = RunFolder::of(survey);
	let mut found_set = BTreeSet::new();
	for word in tool.program_list.iter().chain(&tool.argument_list) {
		for name in word
			.split(|letter: char| letter.is_whitespace() || SHELL_SIGN_LIST.contains(&letter))
			.chain([*word])
			.flat_map(value_list)
		{
			found_set.extend(run_folder.inside_list(name));
			found_set.extend(run_folder.outside_list(name));
		}
		found_set.extend(named_under_root(word.as_bytes(), root));
	}
	found_set.extend(
		tool.program_list
			.iter()
			.filter_map(|program| program_path.path(OsStr::new(program))),
	);
	let target_list: Vec<PathBuf> = found_set
		.iter()
		.filter_map(|path| fs::canonicalize(root.join(path)).ok())
		.collect();
	found_set
		.into_iter()
		.chain(target_list)
		.map(|path| below(&path, root))
		.collect()
}

fn below(path: &Path, root: &Path) -> PathBuf {
	path.strip_prefix(root).unwrap_or(path).to_path_buf()
}
