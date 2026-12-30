use std::os::unix::fs::symlink;

use workspace::Target;

use crate::sandbox::{PLAIN, Sandbox, staged, typed, worktree};

fn warning_list(root_file: &str, prepare: impl Fn(&Sandbox)) -> Vec<String> {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", root_file);
	prepare(&sandbox);
	sandbox.commit("first");
	let shown = sandbox.ready(&worktree()).warning_list;
	assert_eq!(sandbox.ready(&staged()).warning_list, shown);
	shown
}

#[test]
fn nested_setting_is_told_with_the_ways_to_use_it() {
	assert_eq!(
		warning_list(PLAIN, |sandbox| sandbox.write("web/check.toml", PLAIN)),
		[
			"web/check.toml is not read: check --config web/check.toml, or extend = [\"web/check.toml\"] in check.toml"
		]
	);
	assert_eq!(
		warning_list(PLAIN, |sandbox| {
			for folder in ["api", "my web", "tool/a"] {
				sandbox.write(&format!("{folder}/check.toml"), PLAIN);
			}
		}),
		[
			"api/check.toml and 2 more are not read: check --config api/check.toml, or extend = [\"api/check.toml\"] in check.toml"
		]
	);
}

#[test]
fn nested_setting_that_is_used_or_left_out_is_not_told() {
	let quiet = [""; 0];
	let shared = "[check.shared]\ncommand = [\"true\"]\n";

	assert_eq!(
		warning_list("extend = [\"web/check.toml\"]\n", |sandbox| {
			sandbox.write("web/check.toml", shared);
		}),
		quiet
	);
	assert_eq!(
		warning_list(&format!("exclude = [\"web/**\"]\n\n{PLAIN}"), |sandbox| {
			sandbox.write("web/check.toml", PLAIN);
		}),
		quiet
	);
	assert_eq!(
		warning_list(PLAIN, |sandbox| {
			sandbox.write("web/my-check.toml", PLAIN);
			sandbox.write("web/check.toml.old", PLAIN);
		}),
		quiet
	);
}

#[test]
fn setting_behind_the_root_link_is_not_nested() {
	let sandbox = Sandbox::new();
	sandbox.write("dx/check.toml", PLAIN);
	symlink("dx/check.toml", sandbox.root.join("check.toml")).unwrap();
	sandbox.commit("first");

	assert_eq!(sandbox.ready(&worktree()).warning_list, [""; 0]);
	assert_eq!(sandbox.ready(&staged()).warning_list, [""; 0]);
}

#[test]
fn asked_file_is_used_without_a_word_about_the_others() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("api/check.toml", PLAIN);
	sandbox.write("web/check.toml", PLAIN);
	sandbox.commit("first");

	let workspace = sandbox.ready(&typed("web/check.toml", Target::Worktree));

	assert_eq!(workspace.warning_list, [""; 0]);
}

#[test]
fn setting_of_a_repository_inside_is_its_own() {
	let mut sandbox = Sandbox::without_git();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("vendor/lib/check.toml", PLAIN);
	sandbox.write("vendor/lib/.git", "gitdir: ../../elsewhere\n");
	sandbox.caller.directory = sandbox.root.clone();

	assert_eq!(sandbox.ready(&worktree()).warning_list, [""; 0]);
}
