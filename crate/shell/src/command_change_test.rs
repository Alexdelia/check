use std::path::{Path, PathBuf};

use crate::ShellEnv;
use crate::command_change::command_change;
use crate::test_support::environment;

fn changed(variable_list: &[(&str, &str)]) -> ShellEnv {
	let handed = environment(&[
		("MISE_ENV", "ci"),
		("PATH", "//home/me/bin://usr/bin"),
		("TERM", "dumb"),
	]);
	command_change(&environment(variable_list), &handed, Path::new("/r"))
}

#[test]
fn whole_search_path_keeps_the_order_of_the_tool() {
	let change = changed(&[(
		"PATH",
		"/tool/bin:node_modules/.bin:://home/me/bin://usr/bin:/last:/tool/bin",
	)]);

	assert_eq!(
		change.path_list,
		[
			"/tool/bin",
			"/r/node_modules/.bin",
			"/home/me/bin",
			"/usr/bin",
			"/last"
		]
		.map(PathBuf::from)
	);
}

#[test]
fn what_the_tool_set_is_kept_and_its_state_is_not() {
	let change = changed(&[
		("DIRENV_WATCHES", "x"),
		("JUDGE_MODE", "strict"),
		("MISE_ENV", "ci"),
		("PATH", "//usr/bin"),
		("PWD", "/r"),
		("TERM", "dumb"),
		("TOOL_HOME", "//home/me/bin/../tool"),
		("XDG_DATA_DIRS", "/tool/share"),
		("name", "own"),
		("outputs", "own"),
	]);

	assert_eq!(
		change.variable_map,
		environment(&[
			("JUDGE_MODE", "strict"),
			("TOOL_HOME", "/home/me/bin/../tool"),
			("XDG_DATA_DIRS", "/tool/share"),
			("name", "own"),
			("outputs", "own"),
		])
	);
}

#[test]
fn nix_shell_behind_the_command_leaves_its_builder_out() {
	let change = changed(&[
		("PATH", "/nix/store/a/bin"),
		("RUST_SRC_PATH", "/s"),
		("buildInputs", "/nix/store/a"),
		("out", "/r/outputs/out"),
		("outputs", "out"),
		("stdenv", "/nix/store/stdenv"),
	]);

	assert_eq!(change.variable_map, environment(&[("RUST_SRC_PATH", "/s")]));
}
