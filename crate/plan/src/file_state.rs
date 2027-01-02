use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use policy::{FileState, LineEnding, Policy};
use setting::Kind;
use tree::{EndingRule, EntryKind, ending_rule_map};

use crate::basis::Basis;
use crate::check_survey::CheckSurvey;
use crate::link_state::{lost_target, was_link};
use crate::survey::SurveyedFile;
use crate::twin_path::TwinPath;

type Located<'plan> = (usize, &'plan SurveyedFile<'plan>);

pub(crate) fn file_state_list(
	survey: &CheckSurvey<'_>,
	basis: &Basis,
	file_list: &[Located<'_>],
) -> io::Result<Vec<FileState>> {
	let Kind::Policy(policy) = &survey.check.kind else {
		return Ok(vec![FileState::default(); file_list.len()]);
	};
	if matches!(policy, Policy::Executable { shebang: _shebang }) {
		return Ok(mode_list(file_list));
	}
	if matches!(policy, Policy::FileName) {
		return Ok(twin_list(survey, file_list));
	}
	if matches!(policy, Policy::LineEnding { ending: _ending }) {
		return ending_list(survey, file_list);
	}
	if matches!(policy, Policy::Link) {
		return link_list(survey, basis, file_list);
	}
	Ok(vec![FileState::default(); file_list.len()])
}

pub(crate) fn state_map_of<'path>(
	survey: &CheckSurvey<'_>,
	basis: &Basis,
	path_list: impl Iterator<Item = &'path Path>,
) -> io::Result<BTreeMap<PathBuf, FileState>> {
	if let Some(message) = basis.message() {
		return Ok(BTreeMap::from([(
			message.path.clone(),
			message.state.clone(),
		)]));
	}
	let file_list: Vec<Located<'_>> = path_list
		.filter_map(|path| {
			let position = survey.survey.position(path)?;
			Some((position, survey.file(position)?))
		})
		.collect();
	Ok(file_list
		.iter()
		.zip(file_state_list(survey, basis, &file_list)?)
		.filter(|(_, state)| *state != FileState::default())
		.map(|((_, file), state)| (file.path.to_path_buf(), state))
		.collect())
}

fn ending_list(survey: &CheckSurvey<'_>, file_list: &[Located<'_>]) -> io::Result<Vec<FileState>> {
	let view = &survey.survey.view;
	let Some(git) = view.git else {
		return Ok(vec![FileState::default(); file_list.len()]);
	};
	let path_list: Vec<&Path> = file_list.iter().map(|(_, file)| file.path).collect();
	let tree = (!view.is_disk).then_some(&view.listing.tree);
	let rule_map = ending_rule_map(git, tree, &path_list).map_err(io::Error::other)?;
	Ok(path_list
		.iter()
		.map(|path| FileState {
			ending: rule_map.get(*path).map(|rule| match rule {
				EndingRule::CarriageReturnNewline => LineEnding::CarriageReturnNewline,
				EndingRule::Newline => LineEnding::Newline,
			}),
			..FileState::default()
		})
		.collect())
}

fn link_list(
	survey: &CheckSurvey<'_>,
	basis: &Basis,
	file_list: &[Located<'_>],
) -> io::Result<Vec<FileState>> {
	file_list
		.iter()
		.map(|(position, file)| {
			Ok(FileState {
				lost_target: lost_target(survey, *position, file)?,
				was_link: was_link(survey, basis.former_link_map(), file),
				..FileState::default()
			})
		})
		.collect()
}

fn mode_list(file_list: &[Located<'_>]) -> Vec<FileState> {
	file_list
		.iter()
		.map(|(_, file)| FileState {
			is_executable: file.entry.kind == EntryKind::Executable,
			..FileState::default()
		})
		.collect()
}

fn twin_list(survey: &CheckSurvey<'_>, file_list: &[Located<'_>]) -> Vec<FileState> {
	let path_list: Vec<&Path> = file_list.iter().map(|(_, file)| file.path).collect();
	let twin = TwinPath::among(survey.survey, &path_list);
	path_list
		.iter()
		.map(|path| FileState {
			twin: twin.of(path),
			..FileState::default()
		})
		.collect()
}
