use std::os::unix::fs::symlink;

use workspace::OpenErrorKind;

use crate::absent_setting::{assert_error, commit, index, with_first_commit};
use crate::sandbox::{PLAIN, Sandbox, hooked, name_list, typed, worktree};

const OTHER: &str = "[check.other]\ncommand = [\"true\"]\n";

#[test]
fn dead_link_is_an_error_whoever_tracks_it() {
	let help = "link it again, or enter the dev shell that does";
	for prepare in [
		|_: &Sandbox| {},
		|sandbox: &Sandbox| sandbox.commit("link"),
		|sandbox: &Sandbox| sandbox.write(".git/info/exclude", "check.toml\n"),
	] {
		let sandbox = with_first_commit(&[]);
		symlink("dx/gone.toml", sandbox.root.join("check.toml")).unwrap();
		prepare(&sandbox);

		for request in [worktree(), hooked(None, index()), hooked(None, commit())] {
			assert_error(
				&sandbox,
				&request,
				OpenErrorKind::Setting,
				"check.toml links to dx/gone.toml, which does not exist",
				help,
			);
		}
	}
}

#[test]
fn link_to_a_file_that_was_not_added_names_that_file() {
	let sandbox = with_first_commit(&[]);
	symlink("dx/check.toml", sandbox.root.join("check.toml")).unwrap();
	sandbox.commit("link");
	sandbox.write("dx/check.toml", PLAIN);

	assert_error(
		&sandbox,
		&hooked(None, index()),
		OpenErrorKind::Setting,
		"check.toml links to dx/check.toml, which is not in the index",
		"git add dx/check.toml",
	);
}

#[test]
fn link_that_leaves_the_repository_and_comes_back_is_followed_in_the_target() {
	for target in ["../work/dx/check.toml", "../back.toml"] {
		let sandbox = with_first_commit(&[("dx/check.toml", PLAIN)]);
		symlink(
			sandbox.root.join("dx/check.toml"),
			sandbox.path("back.toml"),
		)
		.unwrap();
		symlink(target, sandbox.root.join("check.toml")).unwrap();
		sandbox.commit("link");
		sandbox.write("dx/check.toml", OTHER);

		for request in [hooked(None, index()), hooked(None, commit())] {
			let workspace = sandbox.ready(&request);
			assert_eq!(name_list(&workspace), ["a"], "{target}");
			assert_eq!(workspace.warning_list, [""; 0], "{target}");
		}
		assert_eq!(name_list(&sandbox.ready(&worktree())), ["other"]);
	}
}

#[test]
fn outside_link_that_points_into_the_repository_is_no_outside_file() {
	let sandbox = with_first_commit(&[("dx/shared.toml", PLAIN)]);
	let back = sandbox.path("back.toml");
	symlink("work/dx/shared.toml", sandbox.path("middle.toml")).unwrap();
	symlink("middle.toml", &back).unwrap();
	sandbox.write("dx/shared.toml", OTHER);

	for target in [index(), commit()] {
		let workspace = sandbox.ready(&typed(&back, target));
		assert_eq!(workspace.setting.path.to_str(), Some("dx/shared.toml"));
		assert_eq!(name_list(&workspace), ["a"]);
	}
	let shown = back.display();
	sandbox.write("check.toml", &format!("extend = [\"{shown}\"]\n"));
	assert_error(
		&sandbox,
		&worktree(),
		OpenErrorKind::Setting,
		&format!("path '{shown}' lies in this repository"),
		"write 'dx/shared.toml', relative to the root",
	);
}
