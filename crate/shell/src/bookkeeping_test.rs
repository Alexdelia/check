use std::ffi::OsStr;

use crate::bookkeeping::is_bookkeeping;

#[test]
fn state_of_a_tool_is_no_part_of_the_environment() {
	for name in [
		"DEVENV_CMDLINE",
		"DIRENV_DIFF",
		"DIRENV_WATCHES",
		"__MISE_DIFF",
		"MISE_SHELL",
		"UV",
		"SHLVL",
		"_",
	] {
		assert!(is_bookkeeping(OsStr::new(name)), "{name}");
	}
	for name in [
		"DEVENV_ROOT",
		"DIRENV_CONFIG",
		"MISE_ENV",
		"UV_INDEX",
		"DIRENVX",
		"PATH",
		"__",
	] {
		assert!(!is_bookkeeping(OsStr::new(name)), "{name}");
	}
}
