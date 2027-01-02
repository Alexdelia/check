use std::sync::Arc;

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::entry::Entry;
use crate::glob_cache::GlobCache;
use crate::{FileRule, OwnGlob, PathRegex, SettingError, UnitRule};

pub(crate) const EXCLUDE_KEY: &str = "exclude";
pub const FILE_KEY: &str = "file";
const KEY_LIST: [&str; 3] = [EXCLUDE_KEY, FILE_KEY, "input"];
const NEGATION: char = '!';

pub(crate) fn own_glob_list(
	cache: &GlobCache,
	table: &CheckTable<'_>,
	value: &CheckValue,
	unit: &UnitRule,
) -> Result<Vec<OwnGlob>, SettingError> {
	let mut glob_list = Vec::new();
	let takes_folder = matches!(unit, UnitRule::Directory(_));
	for key in KEY_LIST
		.into_iter()
		.filter(|key| takes_folder || *key != EXCLUDE_KEY)
	{
		let choice = if key == EXCLUDE_KEY {
			&value.exclude
		} else {
			&value.file
		};
		let mut regex_iter = choice.iter().flat_map(|found| &found.regex_list);
		let Some(entry) = table
			.entry_map
			.get(key)
			.filter(|entry| entry.value.get_ref().is_array())
		else {
			continue;
		};
		for element in entry.element_list("a list of patterns")? {
			if element.value.get_ref().is_table() {
				glob_list.extend(
					regex_iter
						.next()
						.map(|regex| own_regex(key, &element, regex)),
				);
			} else {
				glob_list.push(own_glob(cache, key, &element)?);
			}
		}
	}
	Ok(glob_list)
}

fn own_glob(
	cache: &GlobCache,
	key: &'static str,
	element: &Entry<'_>,
) -> Result<OwnGlob, SettingError> {
	let pattern = element.string()?;
	let wanted = pattern
		.strip_prefix(NEGATION)
		.unwrap_or(&pattern)
		.to_owned();
	Ok(OwnGlob {
		key,
		pattern,
		place: element.place().line_text(),
		rule: FileRule::layered(cache, &[wanted], &[], &Arc::default())
			.map_err(|cause| element.error(cause))?,
		takes_no_folder: false,
	})
}

fn own_regex(key: &'static str, element: &Entry<'_>, regex: &PathRegex) -> OwnGlob {
	OwnGlob {
		key,
		pattern: regex.text().to_owned(),
		place: element.place().line_text(),
		rule: FileRule::of_regex(regex.clone()),
		takes_no_folder: false,
	}
}
