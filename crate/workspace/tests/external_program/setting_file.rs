use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use workspace::OpenErrorKind;

use crate::sandbox::{PLAIN, Sandbox, name_list, staged, worktree};

#[test]
fn folder_without_git_and_without_a_setting_is_missing() {
	let sandbox = Sandbox::without_git();

	let error = sandbox.error(&worktree());

	assert_eq!(error.kind, OpenErrorKind::Missing);
	assert_eq!(
		error.message,
		format!(
			"no check.toml in {root} or above",
			root = sandbox.root.display()
		)
	);
}

#[test]
fn broken_setting_keeps_its_place_and_help() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", "[check.a]\ncomand = [\"true\"]\n");

	let error = sandbox.error(&worktree());

	assert_eq!(error.kind, OpenErrorKind::Setting);
	assert_eq!(error.path.as_deref(), Some(Path::new("check.toml")));
	assert_eq!((error.line, error.column), (Some(2), Some(1)));
	assert!(error.help.unwrap().contains("command"));
}

#[test]
fn setting_that_is_not_text_is_a_setting_error() {
	let sandbox = Sandbox::new();
	fs::write(sandbox.root.join("check.toml"), b"\xff\xfe").unwrap();

	assert_eq!(sandbox.error(&worktree()).kind, OpenErrorKind::Setting);
}

#[test]
fn setting_that_cannot_be_read_is_a_setting_error() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	let path = sandbox.root.join("check.toml");
	fs::set_permissions(&path, Permissions::from_mode(0o000)).unwrap();

	let error = sandbox.error(&worktree());

	assert_eq!(error.kind, OpenErrorKind::Setting);
	assert_eq!(error.path.as_deref(), Some(Path::new("check.toml")));
	assert!(error.message.starts_with("cannot read: "));
}

#[test]
fn setting_behind_a_link_is_followed_in_the_target() {
	let sandbox = Sandbox::new();
	sandbox.write("dx/check.toml", PLAIN);
	symlink("dx/check.toml", sandbox.root.join("check.toml")).unwrap();
	symlink("loop.rs", sandbox.root.join("loop.rs")).unwrap();
	sandbox.commit("first");
	sandbox.write("dx/check.toml", "broken");

	assert_eq!(name_list(&sandbox.ready(&staged())), ["a"]);
	assert_eq!(sandbox.error(&worktree()).kind, OpenErrorKind::Setting);
}

#[test]
fn setting_that_is_only_on_the_disk_is_missing_in_the_index() {
	let sandbox = Sandbox::new();
	sandbox.commit("first");
	sandbox.write("check.toml", PLAIN);

	let error = sandbox.error(&staged());

	assert_eq!(error.kind, OpenErrorKind::Setting);
	assert_eq!(error.message, "check.toml is not in the index");
	assert_eq!(
		error.help.as_deref(),
		Some("git add check.toml, or keep it private: a line in .git/info/exclude")
	);
}

#[test]
fn index_is_judged_with_the_setting_that_is_staged() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	sandbox.write("check.toml", "[check.staged]\ncommand = [\"true\"]\n");
	sandbox.run(&["add", "check.toml"]);
	sandbox.write("check.toml", "[check.disk]\ncommand = [\"true\"]\n");
	sandbox.write("new.txt", "new");

	let index = sandbox.ready(&staged());

	assert_eq!(name_list(&index), ["staged"]);
	assert!(index.tree_id.is_some());
	assert!(!index.is_worktree());
	assert_eq!(index.view().read(Path::new("new.txt")).unwrap(), None);
	assert_eq!(name_list(&sandbox.ready(&worktree())), ["disk"]);
}

#[test]
fn file_a_setting_names_that_was_not_added_is_told_apart_from_a_wrong_path() {
	let sandbox = Sandbox::new();
	sandbox.commit("first");
	sandbox.write("new.toml", PLAIN);
	for (setting, name) in [
		("extend = [\"new.toml\"]\n", "new.toml"),
		("[check.shellcheck]\nconfig = \"new.toml\"\n", "new.toml"),
	] {
		sandbox.write("check.toml", setting);
		sandbox.run(&["add", "check.toml"]);

		let error = sandbox.error(&staged());

		assert_eq!(error.message, format!("{name} is not added to git"));
		assert_eq!(error.help, Some(format!("git add {name}")));
		assert!(error.line.is_some());
	}
	sandbox.write("check.toml", "extend = [\"gone.toml\"]\n");
	assert_eq!(
		sandbox.error(&worktree()).message,
		"file 'gone.toml' does not exist"
	);
}
