use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use policy::{FileState, Policy};
use setting::Kind;
use tree::{EntryKind, Tree, configured_flag};

use crate::basis::Basis;
use crate::check_survey::CheckSurvey;
use crate::ending_state::ending_list;
use crate::link_state::{lost_target, was_link};
use crate::survey::SurveyedFile;
use crate::twin_path::TwinPath;

const TRUSTS_MODE: &str = "core.fileMode";

pub(crate) type Located<'plan> = (usize, &'plan SurveyedFile<'plan>);

pub(crate) fn file_state_list(
	survey: &CheckSurvey<'_>,
	basis: &Basis,
	file_list: &[Located<'_>],
) -> io::Result<Vec<FileState>> {
	let Kind::Policy(policy) = &survey.check.kind else {
		return Ok(vec![FileState::default(); file_list.len()]);
	};
	if matches!(policy, Policy::Executable { shebang: _shebang }) {
		return mode_list(survey, file_list);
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

fn mode_list(survey: &CheckSurvey<'_>, file_list: &[Located<'_>]) -> io::Result<Vec<FileState>> {
	let staged = staged_mode_tree(survey)?;
	Ok(file_list
		.iter()
		.map(|(_, file)| {
			let entry = staged
				.as_ref()
				.map_or(Some(file.entry), |tree| tree.get(file.path));
			FileState {
				is_executable: entry.is_some_and(|known| known.kind == EntryKind::Executable),
				..FileState::default()
			}
		})
		.collect())
}

fn staged_mode_tree(survey: &CheckSurvey<'_>) -> io::Result<Option<Tree>> {
	let view = &survey.survey.view;
	let Some(git) = view.git.filter(|_| view.is_disk) else {
		return Ok(None);
	};
	let trusts_disk = configured_flag(git, TRUSTS_MODE).map_err(io::Error::other)?;
	if trusts_disk.unwrap_or(true) {
		return Ok(None);
	}
	git.index_tree(None).map(Some).map_err(io::Error::other)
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
