use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::{Entry, EntryKind};

use crate::check_survey::CheckSurvey;
use crate::project_value::ABSENT;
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
	let followed = survey.link.path_list(position).last();
	if followed.is_some_and(|path| is_kept_out(survey, path)) {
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

fn is_kept_out(survey: &CheckSurvey<'_>, path: &Path) -> bool {
	let view = &survey.survey.view;
	view.worktree.join(path).exists() && view.is_ignored(path).unwrap_or(false)
}
