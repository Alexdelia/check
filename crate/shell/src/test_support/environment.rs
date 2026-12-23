use std::collections::BTreeMap;
use std::ffi::OsString;

pub(crate) fn environment(variable_list: &[(&str, &str)]) -> BTreeMap<OsString, OsString> {
	variable_list
		.iter()
		.map(|(name, value)| (OsString::from(name), OsString::from(value)))
		.collect()
}
