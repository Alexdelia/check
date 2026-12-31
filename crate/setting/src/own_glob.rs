use std::sync::Arc;

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::entry::Entry;
use crate::glob_cache::GlobCache;
use crate::{FileRule, OwnGlob, PathRegex, SettingError};

pub const FILE_KEY: &str = "file";
const KEY_LIST: [&str; 2] = [FILE_KEY, "input"];
const NEGATION: char = '!';

pub(crate) fn own_glob_list(
	cache: &GlobCache,
	table: &CheckTable<'_>,
	value: &CheckValue,
) -> Result<Vec<OwnGlob>, SettingError> {
	let mut glob_list = Vec::new();
	let mut regex_iter = value.file.iter().flat_map(|file| &file.regex_list);
	for key in KEY_LIST {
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
	let place = element.place();
	Ok(OwnGlob {
		key,
		line: place.line(),
		rule: FileRule::layered(cache, &[wanted], &[], &Arc::default())
			.map_err(|cause| element.error(cause))?,
		pattern,
		source: place.source.path.clone(),
	})
}

fn own_regex(key: &'static str, element: &Entry<'_>, regex: &PathRegex) -> OwnGlob {
	let place = element.place();
	OwnGlob {
		key,
		line: place.line(),
		pattern: regex.text().to_owned(),
		rule: FileRule::of_regex(regex.clone()),
		source: place.source.path.clone(),
	}
}
