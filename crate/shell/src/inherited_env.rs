use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use crate::ShellEnv;
use crate::shell_change::shell_change;

const OWN_PREFIX: &[u8] = b"CHECK_";

fn is_own(name: &OsStr) -> bool {
	name.as_bytes().starts_with(OWN_PREFIX)
}

#[must_use]
pub fn inherited_env(variable_map: &BTreeMap<OsString, OsString>) -> ShellEnv {
	let foreign_map = variable_map
		.iter()
		.filter(|(name, _)| !is_own(name))
		.map(|(name, value)| (name.clone(), value.clone()))
		.collect();
	shell_change(&foreign_map, &BTreeMap::new())
}
