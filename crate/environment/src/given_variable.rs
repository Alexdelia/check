use std::ffi::{OsStr, OsString};

use crate::Caller;
use crate::name_pattern::matches;
use crate::variable_name::is_barred;

const SEARCH_PATH: &str = "PATH";

pub fn given_variable_list(
	caller: &Caller,
	pattern_list: &[String],
	is_own: &dyn Fn(&OsStr) -> bool,
) -> Vec<(OsString, OsString)> {
	caller
		.variable_map
		.iter()
		.filter(|(name, _)| {
			*name != SEARCH_PATH
				&& !is_barred(name)
				&& (is_own(name) || pattern_list.iter().any(|pattern| matches(pattern, name)))
		})
		.map(|(name, value)| (name.clone(), value.clone()))
		.collect()
}
