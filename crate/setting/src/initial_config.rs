use std::path::Path;

use crate::{FileRule, Preset};

pub(crate) fn config_to_give<'path>(
	preset: &Preset,
	path_list: &[&'path Path],
) -> Option<&'path Path> {
	if matching(preset.config_place, path_list).next().is_some() {
		return None;
	}
	matching(preset.config_detect, path_list)
		.filter(|path| path.to_str().is_some())
		.min_by_key(|path| (path.components().count(), *path))
}

pub(crate) fn matching<'path>(
	glob_list: &[&str],
	path_list: &[&'path Path],
) -> impl Iterator<Item = &'path Path> {
	let pattern_list: Vec<String> = glob_list.iter().map(|&text| text.to_owned()).collect();
	let rule = FileRule::new(&pattern_list, &[]).unwrap_or_default();
	path_list
		.iter()
		.copied()
		.filter(move |path| rule.selects(path))
}
