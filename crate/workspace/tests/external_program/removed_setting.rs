use std::fs;
use std::path::Path;

use workspace::{OpenErrorKind, Target};

use crate::absent_setting::{assert_error, commit, index, with_first_commit};
use crate::sandbox::{PLAIN, Sandbox, hooked, staged, worktree};

const MOVED: &str = "dx/check.toml";
const OTHER: &str = "[check.other]\ncommand = [\"true\"]\n";
const UNINSTALL: &str = "or stop using check here: check hook uninstall";

fn last_commit(sandbox: &Sandbox) -> String {
	let commit = sandbox.git(&["rev-parse", "HEAD"]);
	commit.chars().take(12).collect()
}

fn moved_to(place: &str) -> (Sandbox, String) {
	let sandbox = with_first_commit(&[(MOVED, PLAIN)]);
	fs::create_dir_all(sandbox.root.join(place).parent().unwrap()).unwrap();
	sandbox.run(&["mv", MOVED, place]);
	sandbox.commit("moved");
	let commit = last_commit(&sandbox);
	sandbox.run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
	(sandbox, commit)
}

#[test]
fn file_an_earlier_commit_moved_away_is_an_error_in_a_hook() {
	for (place, help) in [
		(
			"cfg/check.toml",
			"moved? check hook install --config cfg/check.toml".to_owned(),
		),
		(
			"dx/lint.toml",
			format!("check hook install --config PATH, {UNINSTALL}"),
		),
	] {
		let (sandbox, removal) = moved_to(place);
		sandbox.commit("later");

		for target in [index(), commit(), Target::Worktree] {
			assert_error(
				&sandbox,
				&hooked(Some(MOVED), target),
				OpenErrorKind::Setting,
				&format!("commit {removal} removed {MOVED}, nothing would be judged"),
				&help,
			);
		}

		sandbox.run(&["checkout", "--quiet", "--orphan", "older"]);
		sandbox.run(&["rm", "--quiet", "-r", "--cached", "."]);
		fs::remove_file(sandbox.root.join(place)).unwrap();
		sandbox.commit("never had one");
		assert_eq!(
			sandbox.error(&hooked(Some(MOVED), index())).kind,
			OpenErrorKind::Missing
		);
	}
}

#[test]
fn hook_with_a_path_names_a_file_in_another_folder() {
	let sandbox = with_first_commit(&[("cfg/check.toml", PLAIN)]);

	assert_error(
		&sandbox,
		&hooked(Some(MOVED), index()),
		OpenErrorKind::Setting,
		"no dx/check.toml, cfg/check.toml is not read",
		"check hook install --config cfg/check.toml",
	);
}

#[test]
fn removal_of_the_file_the_hooks_name_is_not_hidden_by_a_root_file() {
	let sandbox = with_first_commit(&[(MOVED, PLAIN), ("check.toml", OTHER)]);
	sandbox.run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
	sandbox.run(&["rm", "--quiet", MOVED]);

	assert_error(
		&sandbox,
		&hooked(Some(MOVED), index()),
		OpenErrorKind::Setting,
		"this commit removes dx/check.toml, the git hooks read it",
		"to read check.toml instead: check hook install --config check.toml",
	);
	sandbox.commit("second");
	assert_error(
		&sandbox,
		&hooked(Some(MOVED), commit()),
		OpenErrorKind::Setting,
		"these commits remove dx/check.toml, the git hooks read it",
		"to read check.toml instead: check hook install --config check.toml",
	);
	sandbox.run(&["update-ref", "-d", "refs/remotes/origin/main"]);
	assert_eq!(
		sandbox.error(&hooked(Some(MOVED), commit())).message,
		"these commits remove dx/check.toml, the git hooks read it"
	);
}

#[test]
fn file_somebody_else_removed_beside_a_root_file_is_not_replaced_by_it() {
	let sandbox = with_first_commit(&[(MOVED, PLAIN), ("check.toml", OTHER)]);
	sandbox.run(&["rm", "--quiet", MOVED]);
	sandbox.commit("removal");
	let removal = last_commit(&sandbox);
	sandbox.run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);

	for is_later in [false, true] {
		if is_later {
			sandbox.commit("later");
		}
		for target in [index(), commit(), Target::Worktree] {
			assert_error(
				&sandbox,
				&hooked(Some(MOVED), target),
				OpenErrorKind::Setting,
				&format!("commit {removal} removed dx/check.toml, the git hooks read it"),
				"to read check.toml instead: check hook install --config check.toml",
			);
		}
	}
}

fn assert_dropped_by_a_merge(root_file: &[(&str, &str)], loss: &str, help: &str) {
	let sandbox = with_first_commit(root_file);
	sandbox.run(&["switch", "--quiet", "--create", "side"]);
	sandbox.write(MOVED, PLAIN);
	sandbox.commit("add");
	sandbox.run(&["switch", "--quiet", "main"]);
	sandbox.commit("other");
	let before = sandbox.open(&hooked(Some(MOVED), index()));
	assert_eq!(before.is_ok(), !root_file.is_empty());

	sandbox.run(&[
		"merge",
		"--quiet",
		"--strategy=ours",
		"--message=merge",
		"side",
	]);
	sandbox.run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);

	let merge = last_commit(&sandbox);
	for target in [index(), commit()] {
		assert_error(
			&sandbox,
			&hooked(Some(MOVED), target),
			OpenErrorKind::Setting,
			&format!("commit {merge} removed dx/check.toml, {loss}"),
			help,
		);
	}
}

#[test]
fn file_a_merge_dropped_is_an_error_in_a_hook() {
	assert_dropped_by_a_merge(
		&[],
		"nothing would be judged",
		&format!("check hook install --config PATH, {UNINSTALL}"),
	);
	assert_dropped_by_a_merge(
		&[("check.toml", OTHER)],
		"the git hooks read it",
		"to read check.toml instead: check hook install --config check.toml",
	);
}

#[test]
fn file_moved_back_to_the_root_is_followed() {
	let sandbox = with_first_commit(&[(MOVED, PLAIN)]);
	sandbox.run(&["mv", MOVED, "check.toml"]);

	for is_committed in [false, true] {
		if is_committed {
			sandbox.commit("back");
		}
		let used = sandbox.ready(&hooked(Some(MOVED), index())).setting.path;
		assert_eq!(used, Path::new("check.toml"));
	}
	let pushed = sandbox.ready(&hooked(Some(MOVED), commit())).setting.path;
	assert_eq!(pushed, Path::new("check.toml"));
}

#[test]
fn first_push_that_removes_the_file_is_an_error() {
	let sandbox = with_first_commit(&[("check.toml", PLAIN)]);
	sandbox.run(&["rm", "--quiet", "check.toml"]);
	sandbox.commit("second");

	assert_error(
		&sandbox,
		&hooked(None, commit()),
		OpenErrorKind::Setting,
		"these commits remove check.toml, nothing would be judged",
		&format!("keep it, {UNINSTALL}"),
	);
}

#[test]
fn help_for_a_file_gone_from_the_disk_keeps_what_was_staged() {
	let sandbox = with_first_commit(&[("check.toml", PLAIN)]);
	sandbox.write("check.toml", OTHER);
	sandbox.run(&["add", "check.toml"]);
	fs::remove_file(sandbox.root.join("check.toml")).unwrap();

	assert_error(
		&sandbox,
		&worktree(),
		OpenErrorKind::Setting,
		"check.toml is in the last commit, not on the disk",
		"git restore check.toml",
	);
	sandbox.run(&["restore", "check.toml"]);
	assert_eq!(sandbox.ready(&staged()).project.check_list[0].name, "other");
}
