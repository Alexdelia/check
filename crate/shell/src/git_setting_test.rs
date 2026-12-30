use std::ffi::OsString;
use std::path::Path;

use crate::git_setting::{git_setting_list, is_git_setting};
use crate::test_support::environment;

const PARAMETER: (&str, &str) = ("GIT_CONFIG_PARAMETERS", "'core.hooksPath=/w/hook'");

fn setting_list(caller: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
	let caller_map = environment(caller);
	let mut found = git_setting_list(
		&|name| caller_map.get(&OsString::from(name)).cloned(),
		Path::new("/w/hook"),
	);
	found.sort();
	found
}

fn expected(setting_list: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
	environment(setting_list).into_iter().collect()
}

#[test]
fn hook_folder_comes_after_the_settings_of_the_caller() {
	assert_eq!(
		setting_list(&[
			("GIT_CONFIG_COUNT", "2"),
			("GIT_CONFIG_KEY_0", "core.hooksPath"),
			("GIT_CONFIG_KEY_1", "user.name"),
			("GIT_CONFIG_PARAMETERS", "'core.hooksPath=/mine'"),
			("GIT_CONFIG_VALUE_0", "/mine"),
			("GIT_CONFIG_VALUE_1", ""),
		]),
		expected(&[
			("GIT_CONFIG_COUNT", "3"),
			("GIT_CONFIG_KEY_0", "core.hooksPath"),
			("GIT_CONFIG_KEY_1", "user.name"),
			("GIT_CONFIG_KEY_2", "core.hooksPath"),
			PARAMETER,
			("GIT_CONFIG_VALUE_0", "/mine"),
			("GIT_CONFIG_VALUE_1", ""),
			("GIT_CONFIG_VALUE_2", "/w/hook"),
		])
	);
}

#[test]
fn broken_settings_of_the_caller_never_hide_the_hook_folder() {
	let alone = expected(&[
		("GIT_CONFIG_COUNT", "1"),
		("GIT_CONFIG_KEY_0", "core.hooksPath"),
		PARAMETER,
		("GIT_CONFIG_VALUE_0", "/w/hook"),
	]);
	assert_eq!(setting_list(&[]), alone);
	assert_eq!(setting_list(&[("GIT_CONFIG_COUNT", "many")]), alone);
	assert_eq!(
		setting_list(&[("GIT_CONFIG_COUNT", "18446744073709551615")]),
		alone
	);
	assert_eq!(
		setting_list(&[("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "a.b")]),
		alone
	);
}

#[test]
fn quote_in_the_hook_folder_stays_in_its_word() {
	let found = git_setting_list(&|_| None, Path::new("/it's/hook"));
	assert!(
		found.contains(&(
			"GIT_CONFIG_PARAMETERS".into(),
			r"'core.hooksPath=/it'\''s/hook'".into()
		)),
		"{found:?}"
	);
}

#[test]
fn only_the_numbered_settings_are_named() {
	for (name, is_setting) in [
		("GIT_CONFIG_COUNT", true),
		("GIT_CONFIG_KEY_0", true),
		("GIT_CONFIG_PARAMETERS", true),
		("GIT_CONFIG_VALUE_10", true),
		("GIT_CONFIG_GLOBAL", false),
		("GIT_CONFIG_NOSYSTEM", false),
	] {
		assert_eq!(is_git_setting(name), is_setting, "{name}");
	}
}
