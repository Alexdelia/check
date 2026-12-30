use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

use crate::builder_noise::{is_builder_noise, output_name_list};

const NOTHING: [&str; 0] = [];

#[test]
fn session_and_builder_names_are_noise() {
	for name in [
		"HOME",
		"TMPDIR",
		"SHLVL",
		"_",
		"GIT_CONFIG_COUNT",
		"GIT_CONFIG_KEY_0",
		"GIT_CONFIG_PARAMETERS",
		"GIT_CONFIG_VALUE_12",
		"NIX_BUILD_TOP",
		"NIX_ENFORCE_PURITY",
		"NIX_GCROOT",
		"HOST_PATH",
		"XDG_DATA_DIRS",
		"out",
		"stdenv",
		"buildInputs",
		"shellHook",
		"doCheck",
		"dontAddDisableDepTrack",
		"__structuredAttrs",
	] {
		assert!(is_builder_noise(OsStr::new(name)), "{name}");
	}
}

#[test]
fn names_a_tool_or_a_project_reads_are_kept() {
	for name in [
		"CC",
		"AR",
		"CONFIG_SHELL",
		"DX_DIR",
		"GIT_CONFIG_GLOBAL",
		"IN_NIX_SHELL",
		"NIX_CFLAGS_COMPILE",
		"NIX_ENFORCE_NO_NATIVE",
		"NIX_HARDENING_ENABLE",
		"NIX_LDFLAGS",
		"NIX_STORE",
		"PKG_CONFIG_PATH",
		"PKG_CONFIG_PATH_FOR_TARGET",
		"RUST_SRC_PATH",
		"SOURCE_DATE_EPOCH",
		"domain",
		"dontrun",
	] {
		assert!(!is_builder_noise(OsStr::new(name)), "{name}");
	}
}

#[test]
fn derivation_outputs_are_named_by_the_shell() {
	let env = BTreeMap::from([(OsString::from("outputs"), OsString::from("out dev\nman"))]);
	assert_eq!(output_name_list(&env), ["out", "dev", "man"]);
	assert_eq!(output_name_list(&BTreeMap::new()), NOTHING);
}
