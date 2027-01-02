use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::{Entry, EntryKind, is_in_version_store};

use crate::check_survey::CheckSurvey;
use crate::project_value::ABSENT;
use crate::repo_path::inside;
use crate::survey::SurveyedFile;

pub(crate) fn lost_target(
	survey: &CheckSurvey<'_>,
	position: usize,
	file: &SurveyedFile<'_>,
) -> io::Result<Option<PathBuf>> {
	let is_absent = survey
		.link
		.text(position)
		.is_some_and(|text| text.ends_with(ABSENT));
	if !is_absent {
		return Ok(None);
	}
	let followed_list = survey.link.path_list(position);
	let stands = if survey.link.wants_folder(position) {
		Path::is_dir
	} else {
		Path::exists
	};
	if followed_list
		.last()
		.is_some_and(|path| is_kept_out(survey, path, stands))
		|| outside_target(survey, followed_list)?.is_some_and(|path| stands(&path))
	{
		return Ok(None);
	}
	let target = survey.survey.link_content(file.path)?;
	Ok(Some(PathBuf::from(OsStr::from_bytes(target))))
}

pub(crate) fn was_link(
	survey: &CheckSurvey<'_>,
	before_map: &BTreeMap<PathBuf, Entry>,
	file: &SurveyedFile<'_>,
) -> bool {
	let Some(before) = before_map.get(file.path) else {
		return false;
	};
	if !file.entry.kind.is_regular() {
		return false;
	}
	if before.id == file.entry.id {
		return true;
	}
	let content_list = survey
		.survey
		.content_list(&[(file.path, before), (file.path, file.entry)]);
	match content_list.as_slice() {
		[Ok(target), Ok(content)] => content.trim_ascii_end() == target.as_slice(),
		_ => false,
	}
}

pub(crate) fn symlink_map<'tree>(
	entry_list: impl Iterator<Item = (&'tree Path, &'tree Entry)>,
) -> BTreeMap<PathBuf, Entry> {
	entry_list
		.filter(|(_, entry)| entry.kind == EntryKind::Symlink)
		.map(|(path, entry)| (path.to_path_buf(), *entry))
		.collect()
}

fn is_kept_out(survey: &CheckSurvey<'_>, path: &Path, stands: fn(&Path) -> bool) -> bool {
	let view = &survey.survey.view;
	stands(&view.worktree.join(path))
		&& (is_in_version_store(path) || view.is_ignored(path).unwrap_or(false))
}

fn outside_target(
	survey: &CheckSurvey<'_>,
	followed_list: &[PathBuf],
) -> io::Result<Option<PathBuf>> {
	let [.., link, lost] = followed_list else {
		return Ok(None);
	};
	let Ok(rest) = lost.strip_prefix(link) else {
		return Ok(None);
	};
	let start = Path::new(OsStr::from_bytes(survey.survey.link_content(link)?));
	let folder = link.parent().unwrap_or(link);
	if start.as_os_str().is_empty() || inside(folder, &start.join(rest)).is_some() {
		return Ok(None);
	}
	let target = survey
		.survey
		.view
		.worktree
		.join(folder)
		.join(start)
		.components()
		.chain(rest.components())
		.collect();
	Ok(Some(target))
}
