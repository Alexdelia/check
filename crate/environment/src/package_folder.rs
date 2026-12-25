use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path};

pub(crate) fn outside_variable(
	name_list: &[String],
	variable_map: &BTreeMap<OsString, OsString>,
	store_folder: &Path,
) -> Option<String> {
	name_list
		.iter()
		.find(|name| {
			variable_map
				.get(OsStr::new(name))
				.is_some_and(|value| leads_outside(value, store_folder))
		})
		.cloned()
}

fn leads_outside(value: &OsStr, store_folder: &Path) -> bool {
	env::split_paths(value)
		.filter(|folder| !folder.as_os_str().is_empty())
		.any(|folder| {
			!folder.starts_with(store_folder)
				|| folder
					.components()
					.any(|component| component == Component::ParentDir)
		})
}
