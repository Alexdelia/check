use std::sync::Arc;

use crate::check_table::CheckTable;
use crate::entry::Entry;
use crate::glob_cache::GlobCache;
use crate::{FileRule, OwnGlob, SettingError};

const KEY_LIST: [&str; 2] = ["file", "input"];
const NEGATION: char = '!';

pub(crate) fn own_glob_list(
	cache: &GlobCache,
	table: &CheckTable<'_>,
) -> Result<Vec<OwnGlob>, SettingError> {
	KEY_LIST
		.iter()
		.filter_map(|&key| table.entry_map.get(key))
		.filter(|entry| entry.value.get_ref().is_array())
		.map(|entry| entry.element_list("a list of patterns"))
		.collect::<Result<Vec<_>, _>>()?
		.concat()
		.iter()
		.map(|element| own_glob(cache, element))
		.collect()
}

fn own_glob(cache: &GlobCache, element: &Entry<'_>) -> Result<OwnGlob, SettingError> {
	let pattern = element.string()?;
	let wanted = pattern
		.strip_prefix(NEGATION)
		.unwrap_or(&pattern)
		.to_owned();
	let place = element.place();
	Ok(OwnGlob {
		line: place.line(),
		rule: FileRule::layered(cache, &[wanted], &[], &Arc::default())
			.map_err(|cause| element.error(cause))?,
		pattern,
		source: place.source.path.clone(),
	})
}
