use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use workspace::{OpenErrorKind, OpenRequest, SettingOrigin, SettingRequest, Target};

use crate::sandbox::{PLAIN, Sandbox, hooked, name_list, typed, worktree};

const OTHER: &str = "[check.other]\ncommand = [\"true\"]\n";

fn named(path: impl Into<PathBuf>, is_hook: bool) -> OpenRequest {
	OpenRequest {
		setting: SettingRequest {
			is_hook,
			typed: None,
			variable: Some(path.into()),
		},
		..OpenRequest::default()
	}
}

fn used(sandbox: &Sandbox, request: &OpenRequest) -> (String, SettingOrigin, Vec<String>) {
	let workspace = sandbox.ready(request);
	(
		workspace.setting.path.display().to_string(),
		workspace.setting.origin,
		name_list(&workspace)
			.into_iter()
			.map(str::to_owned)
			.collect(),
	)
}

fn with_other_file(root_file: Option<&str>) -> Sandbox {
	let sandbox = Sandbox::new();
	sandbox.write("dx/check.toml", OTHER);
	if let Some(text) = root_file {
		sandbox.write("check.toml", text);
	}
	sandbox.commit("first");
	sandbox
}

#[test]
fn typed_path_is_read_from_the_current_folder_and_wins() {
	let mut sandbox = with_other_file(Some(PLAIN));
	let whole = sandbox.root.join("dx/check.toml");
	let expected = (
		"dx/check.toml".to_owned(),
		SettingOrigin::Typed,
		vec!["other".to_owned()],
	);

	assert_eq!(
		used(&sandbox, &typed("dx/check.toml", Target::Worktree)),
		expected
	);
	assert_eq!(used(&sandbox, &typed(whole, Target::Worktree)), expected);
	sandbox.caller.directory = sandbox.root.join("dx");
	for path in ["check.toml", "./check.toml", "../dx/check.toml"] {
		for target in [
			Target::Worktree,
			Target::Index(None),
			Target::Commit("HEAD".to_owned()),
		] {
			let mut request = typed(path, target);
			request.setting.variable = Some("gone.toml".into());
			assert_eq!(used(&sandbox, &request), expected, "{path}");
		}
	}
	assert_eq!(
		used(&sandbox, &typed("../check.toml", Target::Worktree)).0,
		"check.toml"
	);
}

#[test]
fn variable_is_relative_to_the_root_and_needs_a_project_without_a_root_file() {
	let mut sandbox = with_other_file(None);
	sandbox.caller.directory = sandbox.root.join("dx");

	assert_eq!(
		used(&sandbox, &named("dx/check.toml", false)),
		(
			"dx/check.toml".to_owned(),
			SettingOrigin::Variable,
			vec!["other".to_owned()]
		)
	);

	sandbox.write("check.toml", PLAIN);
	let error = sandbox.error(&named("dx/check.toml", false));
	assert_eq!(error.kind, OpenErrorKind::Usage);
	assert_eq!(
		error.message,
		"2 settings: check.toml and CHECK_CONFIG=dx/check.toml"
	);
	assert_eq!(
		error.help.as_deref(),
		Some("say which one: --config check.toml, or unset CHECK_CONFIG")
	);
	for path in [PathBuf::from("check.toml"), sandbox.root.join("check.toml")] {
		assert_eq!(used(&sandbox, &named(path, false)).1, SettingOrigin::Root);
	}
}

#[test]
fn hook_takes_the_root_file_and_never_the_variable() {
	let sandbox = with_other_file(Some(PLAIN));
	assert_eq!(
		used(&sandbox, &named("dx/check.toml", true)),
		(
			"check.toml".to_owned(),
			SettingOrigin::Root,
			vec!["a".to_owned()]
		)
	);

	fs::remove_file(sandbox.root.join("check.toml")).unwrap();
	sandbox.commit("without");
	let error = sandbox.error(&named("dx/check.toml", true));
	assert_eq!(error.kind, OpenErrorKind::Setting);
	assert_eq!(
		error.message,
		"no check.toml, and the git hooks do not read CHECK_CONFIG"
	);
	assert_eq!(
		error.help.as_deref(),
		Some("check hook install --config dx/check.toml")
	);
}

#[test]
fn path_a_hook_carries_is_relative_to_the_root() {
	let mut sandbox = with_other_file(None);
	sandbox.caller.directory = sandbox.root.join("dx");

	for target in [Target::Index(None), Target::Commit("HEAD".to_owned())] {
		assert_eq!(
			used(&sandbox, &hooked(Some("dx/check.toml"), target)).0,
			"dx/check.toml"
		);
	}
}

#[test]
fn path_a_hook_carries_that_is_gone_gives_way_to_the_root_file() {
	let sandbox = with_other_file(Some(PLAIN));

	let workspace = sandbox.ready(&hooked(Some("gone/check.toml"), Target::Index(None)));

	assert_eq!(workspace.setting.path, Path::new("check.toml"));
	assert_eq!(
		workspace.warning_list,
		[
			"the git hooks name gone/check.toml, which is not here, check.toml is used: check hook install --config check.toml",
			"dx/check.toml is not read: check --config dx/check.toml, or extend = [\"dx/check.toml\"] in check.toml",
		]
	);
}

#[test]
fn file_outside_of_the_repository_is_read_from_the_disk_for_every_target() {
	let sandbox = with_other_file(None);
	let outside = sandbox.path("own.toml");
	fs::write(&outside, PLAIN).unwrap();
	let shown = outside.display().to_string();

	for target in [
		Target::Worktree,
		Target::Index(None),
		Target::Commit("HEAD".to_owned()),
	] {
		let (path, _, check_list) = used(&sandbox, &typed(&outside, target.clone()));
		assert_eq!((path, check_list), (shown.clone(), vec!["a".to_owned()]));
		let relative = used(&sandbox, &typed("../own.toml", target));
		assert_eq!(fs::canonicalize(relative.0).unwrap(), outside);
	}
}

#[test]
fn file_of_another_worktree_is_refused() {
	let sandbox = with_other_file(Some(PLAIN));
	let linked = sandbox.path("linked");
	sandbox.run(&["worktree", "add", "-b", "side", linked.to_str().unwrap()]);
	symlink(&linked, sandbox.path("alias")).unwrap();

	for given in [
		linked.join("dx/check.toml"),
		PathBuf::from("../linked/dx/check.toml"),
		sandbox.path("alias/dx/check.toml"),
	] {
		let error = sandbox.error(&typed(given.clone(), Target::Worktree));

		assert_eq!(error.kind, OpenErrorKind::Usage);
		assert_eq!(
			error.message,
			format!(
				"{given} lies in another worktree of this repository",
				given = given.display()
			)
		);
		assert_eq!(
			error.help.as_deref(),
			Some("give it relative to the root: dx/check.toml")
		);
	}
}

#[test]
fn folder_without_git_is_the_root_of_a_typed_file() {
	let mut sandbox = Sandbox::without_git();
	sandbox.write("dx/check.toml", OTHER);
	sandbox.write("a/b.txt", "b");

	assert_eq!(
		used(&sandbox, &typed("dx/check.toml", Target::Worktree)).0,
		"dx/check.toml"
	);
	assert_eq!(used(&sandbox, &named("dx/check.toml", false)).2, ["other"]);
	assert_eq!(sandbox.error(&worktree()).kind, OpenErrorKind::Missing);

	sandbox.caller.directory = sandbox.root.join("a");
	let workspace = sandbox.ready(&typed("../dx/check.toml", Target::Worktree));
	assert_eq!(workspace.root, sandbox.root.join("a"));
	assert_eq!(name_list(&workspace), ["other"]);
}
