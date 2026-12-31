use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::environment_survey::UV_VARIABLE;
use crate::found_environment::ACTIVE_ENVIRONMENT_LIST;
use crate::tool_folder::named_list;
use crate::variable_name::{CERTIFICATE_LIST, USER_FOLDER_LIST};
use crate::{Caller, FoundEnvironment};

fn is_given(value: Option<&OsStr>) -> bool {
	value.is_some_and(|text| !text.is_empty())
}

#[must_use]
pub fn terminal_variable_map(caller: &Caller) -> BTreeMap<OsString, OsString> {
	let known = |name: &str, is_there: fn(&Path) -> bool| {
		let value = caller.variable(name)?;
		let path = Path::new(value);
		(path.is_absolute() && is_there(path)).then(|| (OsString::from(name), value.to_owned()))
	};
	let uv = caller
		.variable(UV_VARIABLE)
		.filter(|value| !value.is_empty())
		.map(|value| (UV_VARIABLE.into(), value.to_owned()));
	named_list(caller)
		.chain(
			USER_FOLDER_LIST
				.iter()
				.filter_map(|name| known(name, Path::is_dir)),
		)
		.chain(
			CERTIFICATE_LIST
				.iter()
				.filter_map(|name| known(name, Path::is_file)),
		)
		.chain(uv)
		.chain(FoundEnvironment::active(caller).map_or_default(|found| found.variable_map))
		.collect()
}

pub(crate) fn completed_map(
	caller: &Caller,
	terminal_map: &BTreeMap<OsString, OsString>,
) -> BTreeMap<OsString, OsString> {
	let terminal = Caller {
		variable_map: terminal_map.clone(),
		..Caller::default()
	};
	let has_active = ACTIVE_ENVIRONMENT_LIST
		.iter()
		.any(|name| is_given(caller.variable(name)));
	let left_map = if has_active {
		FoundEnvironment::active(&terminal).map_or_default(|found| found.variable_map)
	} else {
		BTreeMap::new()
	};
	let mut variable_map = caller.variable_map.clone();
	for (name, value) in terminal_map {
		let is_known = is_given(variable_map.get(name).map(OsString::as_os_str));
		if !is_known && !left_map.contains_key(name) {
			drop(variable_map.insert(name.clone(), value.clone()));
		}
	}
	variable_map
}
