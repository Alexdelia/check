use std::collections::BTreeMap;
use std::ffi::OsString;

use crate::ShellEnv;
use crate::shell_change::shell_change;

#[must_use]
pub fn inherited_env(variable_map: &BTreeMap<OsString, OsString>) -> ShellEnv {
	shell_change(variable_map, &BTreeMap::new())
}
