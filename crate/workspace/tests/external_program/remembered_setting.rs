use std::fs;
use std::path::PathBuf;

use workspace::{OpenErrorKind, OpenRequest, SettingRequest, Target};

use crate::absent_setting::{assert_error, commit, index, with_first_commit};
use crate::sandbox::{PLAIN, hooked, typed};

const LINT: &str = "dx/lint.toml";

fn by_variable(path: impl Into<PathBuf>) -> OpenRequest {
	OpenRequest {
		setting: SettingRequest {
			variable: Some(path.into()),
			..SettingRequest::default()
		},
		..OpenRequest::default()
	}
}

#[test]
fn hook_names_the_file_a_run_by_hand_used() {
	for request in [by_variable(LINT), typed(LINT, Target::Worktree)] {
		let sandbox = with_first_commit(&[(LINT, PLAIN)]);
		assert_eq!(
			sandbox.error(&hooked(None, index())).kind,
			OpenErrorKind::Missing
		);

		drop(sandbox.ready(&request));

		for target in [index(), commit()] {
			assert_error(
				&sandbox,
				&hooked(None, target),
				OpenErrorKind::Setting,
				"no check.toml, runs by hand read dx/lint.toml",
				"check hook install --config dx/lint.toml",
			);
		}
		sandbox.run(&["rm", "--quiet", LINT]);
		assert_eq!(
			sandbox.error(&hooked(None, index())).kind,
			OpenErrorKind::Missing
		);
	}
}

#[test]
fn file_of_one_run_beside_the_repository_is_not_remembered() {
	let sandbox = with_first_commit(&[]);
	let outside = sandbox.path("try.toml");
	fs::write(&outside, PLAIN).unwrap();

	drop(sandbox.ready(&typed(outside, Target::Worktree)));

	assert_eq!(
		sandbox.error(&hooked(None, index())).kind,
		OpenErrorKind::Missing
	);
}

#[test]
fn file_git_does_not_hold_is_named_when_the_variable_gave_it() {
	for place in ["outside", "ignored"] {
		let sandbox = with_first_commit(&[(".gitignore", "own.toml\n")]);
		let (whole, name) = if place == "outside" {
			let path = sandbox.path("lint.toml");
			(path.clone(), path.to_str().unwrap().to_owned())
		} else {
			(sandbox.root.join("own.toml"), "own.toml".to_owned())
		};
		fs::write(&whole, PLAIN).unwrap();

		drop(sandbox.ready(&by_variable(&name)));

		for target in [index(), commit()] {
			assert_error(
				&sandbox,
				&hooked(None, target),
				OpenErrorKind::Setting,
				&format!("no check.toml, runs by hand read {name}"),
				&format!("check hook install --config {name}"),
			);
		}
		fs::remove_file(&whole).unwrap();
		assert_eq!(
			sandbox.error(&hooked(None, index())).kind,
			OpenErrorKind::Missing
		);
	}
}

#[test]
fn file_of_the_nix_store_gets_no_help_that_install_refuses() {
	let sandbox = with_first_commit(&[]);
	let request = OpenRequest {
		setting: SettingRequest {
			is_hook: true,
			..by_variable("/nix/store/1-setting/check.toml").setting
		},
		target: index(),
		..OpenRequest::default()
	};

	assert_error(
		&sandbox,
		&request,
		OpenErrorKind::Setting,
		"no check.toml, and the git hooks do not read CHECK_CONFIG",
		"keep the settings in a file of the repository: the git hooks cannot name one of the nix store",
	);
}
