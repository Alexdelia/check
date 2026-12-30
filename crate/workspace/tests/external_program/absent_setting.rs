use std::fs;

use workspace::{OpenErrorKind, OpenRequest, SettingRequest, Target};

use crate::sandbox::{PLAIN, Sandbox, hooked, staged, targeted, typed, worktree};

const UNINSTALL: &str = "or stop using check here: check hook uninstall";

pub(crate) fn commit() -> Target {
	Target::Commit("HEAD".to_owned())
}

pub(crate) fn index() -> Target {
	Target::Index(None)
}

pub(crate) fn with_first_commit(file_list: &[(&str, &str)]) -> Sandbox {
	let sandbox = Sandbox::new();
	sandbox.write("a.txt", "a");
	for (name, text) in file_list {
		sandbox.write(name, text);
	}
	sandbox.commit("first");
	sandbox
}

#[track_caller]
pub(crate) fn assert_error(
	sandbox: &Sandbox,
	request: &OpenRequest,
	kind: OpenErrorKind,
	message: &str,
	help: &str,
) {
	let error = sandbox.error(request);
	assert_eq!(error.message, message);
	assert_eq!(error.help.as_deref(), Some(help));
	assert_eq!(error.kind, kind);
}

#[test]
fn asked_file_that_is_not_there_is_an_error() {
	let sandbox = with_first_commit(&[("check.toml", PLAIN)]);
	for target in [Target::Worktree, index(), commit()] {
		assert_error(
			&sandbox,
			&typed("dx/a b.toml", target),
			OpenErrorKind::Setting,
			"dx/a b.toml does not exist",
			"check init --config 'dx/a b.toml'",
		);
	}
	fs::remove_file(sandbox.root.join("check.toml")).unwrap();
	assert_error(
		&sandbox,
		&OpenRequest {
			setting: SettingRequest {
				variable: Some("gone.toml".into()),
				..SettingRequest::default()
			},
			..OpenRequest::default()
		},
		OpenErrorKind::Setting,
		"CHECK_CONFIG names gone.toml, which does not exist",
		"check init --config gone.toml",
	);
}

#[test]
fn file_that_was_not_added_is_named_with_the_way_to_add_it() {
	let sandbox = with_first_commit(&[]);
	sandbox.write("check.toml", PLAIN);
	sandbox.write("dx/check.toml", PLAIN);
	let help = "git add check.toml, or keep it private: a line in .git/info/exclude";

	for request in [staged(), hooked(None, index())] {
		assert_error(
			&sandbox,
			&request,
			OpenErrorKind::Setting,
			"check.toml is not in the index",
			help,
		);
	}
	assert_error(
		&sandbox,
		&hooked(Some("dx/check.toml"), index()),
		OpenErrorKind::Setting,
		"dx/check.toml is not in the index",
		"git add dx/check.toml, or keep it private: a line in .git/info/exclude",
	);
	assert_error(
		&sandbox,
		&hooked(None, commit()),
		OpenErrorKind::Setting,
		"check.toml is not in the commit",
		"git add check.toml, then commit it",
	);
	assert_error(
		&sandbox,
		&targeted(commit()),
		OpenErrorKind::Setting,
		"check.toml is not in commit HEAD",
		"a commit is judged with the setting it holds, or with one outside of the repository: --config PATH",
	);

	sandbox.write(".git/info/exclude", "check.toml\n");
	for request in [staged(), hooked(None, index()), hooked(None, commit())] {
		assert_eq!(
			sandbox.ready(&request).setting.path.to_str(),
			Some("check.toml")
		);
	}
}

#[test]
fn commit_that_removes_the_file_is_an_error() {
	let sandbox = with_first_commit(&[("check.toml", PLAIN)]);
	sandbox.run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
	sandbox.run(&["rm", "--quiet", "check.toml"]);

	assert_error(
		&sandbox,
		&hooked(None, index()),
		OpenErrorKind::Setting,
		"this commit removes check.toml, nothing would be judged",
		&format!("git restore --staged --worktree check.toml, {UNINSTALL}"),
	);
	assert_error(
		&sandbox,
		&worktree(),
		OpenErrorKind::Setting,
		"check.toml is in the last commit, not on the disk",
		"git restore --staged --worktree check.toml",
	);

	sandbox.commit("second");
	assert_error(
		&sandbox,
		&hooked(None, commit()),
		OpenErrorKind::Setting,
		"these commits remove check.toml, nothing would be judged",
		&format!("keep it, {UNINSTALL}"),
	);
	assert_eq!(
		sandbox.error(&hooked(None, index())).kind,
		OpenErrorKind::Missing
	);
}

#[test]
fn moved_file_is_named_with_the_command_that_uses_it() {
	let sandbox = with_first_commit(&[("check.toml", PLAIN)]);
	fs::create_dir_all(sandbox.root.join("dx")).unwrap();
	sandbox.run(&["mv", "check.toml", "dx/check.toml"]);

	assert_error(
		&sandbox,
		&hooked(None, index()),
		OpenErrorKind::Setting,
		"this commit removes check.toml, nothing would be judged",
		"moved? check hook install --config dx/check.toml",
	);
	assert_error(
		&sandbox,
		&worktree(),
		OpenErrorKind::Setting,
		"check.toml is in the last commit, not on the disk",
		"moved? check --config dx/check.toml",
	);
}

#[test]
fn nested_file_without_a_root_file_is_an_error_that_names_it() {
	let sandbox = with_first_commit(&[("web/check.toml", PLAIN)]);

	assert_error(
		&sandbox,
		&hooked(None, index()),
		OpenErrorKind::Setting,
		"no check.toml at the root, web/check.toml is not read",
		"check hook install --config web/check.toml, or a check.toml with extend = [\"web/check.toml\"]",
	);
	assert_error(
		&sandbox,
		&worktree(),
		OpenErrorKind::Setting,
		"no check.toml at the root, web/check.toml is not read",
		"check --config web/check.toml, or a check.toml with extend = [\"web/check.toml\"]",
	);
}

#[test]
fn file_only_this_checkout_ignores_is_an_error_where_it_is_not_written() {
	let sandbox = with_first_commit(&[(".gitignore", "/check.toml\n/dx/\n")]);
	let help = "write it again, or enter the dev shell that writes it";
	for (path, request) in [
		("check.toml", worktree()),
		("check.toml", hooked(None, index())),
		("dx/own.toml", hooked(Some("dx/own.toml"), index())),
	] {
		assert_error(
			&sandbox,
			&request,
			OpenErrorKind::Setting,
			&format!("{path} is ignored by git and is not here"),
			help,
		);
	}

	sandbox.write(".gitignore", "*.toml\n");
	sandbox.commit("every toml file");
	assert_eq!(
		sandbox.error(&hooked(None, index())).kind,
		OpenErrorKind::Missing
	);
}

#[test]
fn folder_is_told_apart_from_a_file() {
	let sandbox = with_first_commit(&[("check.toml", PLAIN), ("web/check.toml", PLAIN)]);

	assert_error(
		&sandbox,
		&typed("web", Target::Worktree),
		OpenErrorKind::Setting,
		"web is not a file",
		"check --config web/check.toml",
	);
}

#[test]
fn project_that_never_had_a_setting_is_missing_one() {
	let sandbox = with_first_commit(&[]);
	let root = sandbox.root.display().to_string();
	for (request, file, place) in [
		(worktree(), "check.toml", root.as_str()),
		(hooked(None, index()), "check.toml", root.as_str()),
		(hooked(None, commit()), "check.toml", "commit HEAD"),
		(
			hooked(Some("dx/check.toml"), index()),
			"dx/check.toml",
			root.as_str(),
		),
	] {
		assert_error(
			&sandbox,
			&request,
			OpenErrorKind::Missing,
			&format!("no {file} in {place}"),
			"check init",
		);
	}
	assert_error(
		&sandbox,
		&hooked(Some("/gone/check.toml"), index()),
		OpenErrorKind::Setting,
		"the git hooks read /gone/check.toml, which does not exist",
		"check hook install --config PATH",
	);
}
