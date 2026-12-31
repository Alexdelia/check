use std::collections::BTreeMap;
use std::io;
use std::iter;
use std::path::{Path, PathBuf};

use setting::FileRule;

use crate::repo_path::inside;
use crate::submodule_text::submodule_text;
use crate::survey::Survey;

pub(crate) const GLOB_SIGN_LIST: [char; 5] = ['*', '?', '[', '\\', '{'];
pub(crate) const NEGATION: char = '!';

pub(crate) fn literal_map(
	rule: &FileRule,
	survey: &Survey<'_>,
) -> io::Result<BTreeMap<PathBuf, String>> {
	let mut found = BTreeMap::new();
	for pattern in pattern_iter(rule) {
		if let Some(path) = literal_path(pattern)
			&& rule.selects_kept(&path)
			&& let Some(value) = ignored_value(&path, survey)?
		{
			drop(found.insert(path, value));
		}
	}
	Ok(found)
}

pub(crate) fn ignored_value(path: &Path, survey: &Survey<'_>) -> io::Result<Option<String>> {
	if survey.view.listing.tree.contains(path) {
		return Ok(None);
	}
	submodule_text(survey, path).map_or_else(|| survey.worktree_value(path), |text| Ok(Some(text)))
}

pub(crate) fn literal_path(pattern: &str) -> Option<PathBuf> {
	if pattern.starts_with(NEGATION) || pattern.contains(GLOB_SIGN_LIST) || pattern.ends_with('/') {
		return None;
	}
	let relative = pattern.strip_prefix('/').unwrap_or(pattern);
	inside(Path::new(""), Path::new(relative)).filter(|path| !path.as_os_str().is_empty())
}

pub(crate) fn pattern_iter(rule: &FileRule) -> impl Iterator<Item = &str> {
	iter::successors(Some(rule), |layer| layer.addition.as_deref())
		.flat_map(|layer| layer.pattern_list.iter().map(String::as_str))
}
