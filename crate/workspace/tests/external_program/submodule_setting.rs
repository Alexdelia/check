use std::fs;

use workspace::{BaseDefinition, OpenErrorKind, Target};

use crate::absent_setting::{assert_error, commit, index};
use crate::sandbox::{PLAIN, Sandbox, hooked, name_list, targeted, typed, worktree};

const OTHER: &str = "[check.other]\ncommand = [\"true\"]\n";

fn with_submodule() -> Sandbox {
	let sandbox = Sandbox::new();
	let library = sandbox.path("library");
	fs::create_dir_all(library.join("deep")).unwrap();
	fs::write(library.join("deep/shared.toml"), PLAIN).unwrap();
	for argument_list in [
		["init", "--quiet"].as_slice(),
		&["add", "--all"],
		&["commit", "--quiet", "--message", "shared"],
	] {
		drop(sandbox.git_in(&library, argument_list));
	}
	sandbox.run(&[
		"-c",
		"protocol.file.allow=always",
		"submodule",
		"--quiet",
		"add",
		library.to_str().unwrap(),
		"sub",
	]);
	sandbox.write("check.toml", "extend = [\"sub/deep/shared.toml\"]\n");
	sandbox.commit("first");
	sandbox
}

#[test]
fn setting_in_a_submodule_is_read_from_the_recorded_commit() {
	let sandbox = with_submodule();
	sandbox.write("sub/deep/shared.toml", OTHER);

	assert_eq!(name_list(&sandbox.ready(&worktree())), ["other"]);
	for target in [index(), commit()] {
		assert_eq!(
			name_list(&sandbox.ready(&hooked(None, target.clone()))),
			["a"]
		);
		assert_eq!(
			name_list(&sandbox.ready(&typed("sub/deep/shared.toml", target))),
			["a"]
		);
	}
	sandbox.write("a.txt", "a");
	let request = targeted(Target::Index(None));
	assert_eq!(
		sandbox.ready(&request).base.unwrap().definition,
		BaseDefinition::Unknown
	);
}

#[test]
fn setting_the_recorded_commit_does_not_hold_is_told_without_git_add() {
	let sandbox = with_submodule();
	sandbox.write("sub/new.toml", PLAIN);
	let message = "sub/new.toml is not in the commit recorded for the submodule sub";
	let help = "commit it in sub, then git add sub";

	assert_error(
		&sandbox,
		&typed("sub/new.toml", index()),
		OpenErrorKind::Setting,
		message,
		help,
	);
	sandbox.write("check.toml", "extend = [\"sub/new.toml\"]\n");
	sandbox.run(&["add", "check.toml"]);
	assert_error(
		&sandbox,
		&hooked(None, index()),
		OpenErrorKind::Setting,
		message,
		help,
	);
}

#[test]
fn submodule_that_is_not_checked_out_is_told() {
	let sandbox = with_submodule();
	sandbox.run(&["submodule", "--quiet", "deinit", "--force", "sub"]);
	fs::remove_dir_all(sandbox.root.join(".git/modules/sub")).unwrap();

	for request in [
		worktree(),
		hooked(None, index()),
		hooked(None, commit()),
		hooked(Some("sub/deep/shared.toml"), index()),
		typed("sub/deep/shared.toml", Target::Worktree),
	] {
		assert_error(
			&sandbox,
			&request,
			OpenErrorKind::Setting,
			"the submodule sub is not checked out",
			"git submodule update --init sub",
		);
	}

	sandbox.write("check.toml", PLAIN);
	sandbox.run(&["add", "check.toml"]);
	let error = sandbox.error(&hooked(Some("sub/deep/shared.toml"), index()));
	assert_eq!(error.message, "the submodule sub is not checked out");
}

#[test]
fn wrong_path_in_a_submodule_is_a_wrong_path() {
	let sandbox = with_submodule();
	sandbox.write("check.toml", "extend = [\"sub/none.toml\"]\n");

	let error = sandbox.error(&worktree());

	assert_eq!(error.message, "file 'sub/none.toml' does not exist");
}
