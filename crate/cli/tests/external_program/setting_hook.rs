use std::env;
use std::fs;

use assert_cmd::Command;
use insta::assert_snapshot;

use crate::project::{Ended, Project, SETTING, ended};
use crate::setting_choice::{MOVED, moved};

const CONFLICT: &str = "<<<<<<< ours\n=======\n>>>>>>> theirs\n";
const OTHER: &str = "[check.other]\ncommand = [\"true\"]\n";

fn installed(project: &Project, argument_list: &[&str]) {
	let ended = project.check(&[&["hook", "install"], argument_list].concat());
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
}

fn commit(project: &Project, text: &str) -> Ended {
	project.write("data.txt", text);
	project.git_end(&["commit", "--all", "--message", "next"])
}

fn with_variable(project: &Project, value: &str, argument_list: &[&str]) -> Ended {
	ended(
		project
			.command(&project.root())
			.args(argument_list)
			.env("CHECK_CONFIG", value),
	)
}

#[track_caller]
fn assert_plain_install_keeps_the_path(project: &Project) {
	for argument_list in [
		["hook", "install"].as_slice(),
		&["hook", "status"],
		&["doctor"],
	] {
		let told = project.check(argument_list);
		assert_eq!(told.code, Some(0_i32), "{told:?}");
		let text = [told.output.as_str(), &told.error].concat();
		for expected in [
			"dx/check.toml is not here, the git hooks use check.toml",
			"check hook install --config check.toml",
		] {
			assert!(text.contains(expected), "{argument_list:?} {told:?}");
		}
		assert!(project.read(".git/hooks/pre-commit").contains(MOVED));
	}
}

#[test]
fn a_hook_reads_the_file_it_was_installed_with() {
	for by_variable in [false, true] {
		let project = moved();
		if by_variable {
			let ended = with_variable(&project, MOVED, &["hook", "install"]);
			assert_eq!(ended.code, Some(0_i32), "{ended:?}");
		} else {
			installed(&project, &["--config", MOVED]);
		}
		assert_ne!(commit(&project, CONFLICT).code, Some(0_i32));
		assert_eq!(commit(&project, "new\n").code, Some(0_i32));

		installed(&project, &[]);
		assert_ne!(commit(&project, CONFLICT).code, Some(0_i32));
		let status = project.check(&["hook", "status"]);
		assert_eq!(status.output.matches("current").count(), 4, "{status:?}");
		assert!(status.output.contains("the git hooks read dx/check.toml"));
		let doctor = with_variable(&project, MOVED, &["doctor"]);
		assert!(!doctor.error.contains("hook install"), "{doctor:?}");
	}
}

#[test]
fn a_hook_without_a_path_never_uses_the_variable() {
	let project = moved();
	installed(&project, &[]);
	project.write("data.txt", "new\n");
	let refused = ended(
		project
			.sandboxed(Command::new("git"), &project.root())
			.args(["commit", "--all", "--message", "next"])
			.env("CHECK_CONFIG", MOVED),
	);
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
	assert_snapshot!("variable_in_a_hook", refused.error);
}

#[test]
fn a_file_the_hooks_do_not_read_is_told() {
	let project = moved();
	installed(&project, &[]);
	for argument_list in [["--full"].as_slice(), &["hook", "status"], &["doctor"]] {
		let told = with_variable(&project, MOVED, argument_list);
		assert_eq!(told.code, Some(0_i32), "{told:?}");
		let text = [told.output.as_str(), &told.error].concat();
		assert!(
			text.contains("the git hooks read check.toml, not dx/check.toml"),
			"{argument_list:?} {told:?}"
		);
		assert!(
			text.contains("check hook install --config dx/check.toml"),
			"{argument_list:?} {told:?}"
		);
	}
}

#[test]
fn an_install_that_would_refuse_every_commit_says_so() {
	let project = moved();
	let told = project.check(&["hook", "install"]);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	assert_snapshot!("nested_only", told.error);
	assert!(project.root().join(".git/hooks/pre-commit").exists());

	let empty = Project::new(&[("a.txt", "x\n")]);
	let quiet = empty.check(&["hook", "install"]);
	assert_eq!((quiet.code, quiet.error.as_str()), (Some(0_i32), ""));
}

#[test]
fn a_path_that_cannot_last_is_not_written_in_a_hook() {
	let project = moved();
	for (path, code) in [("gone.toml", 78_i32), ("dx", 78_i32)] {
		let refused = project.check(&["hook", "install", "--config", path]);
		assert_eq!(refused.code, Some(code), "{refused:?}");
	}
	assert!(!project.root().join(".git/hooks/pre-commit").exists());
}

#[test]
fn a_file_moved_back_to_the_root_is_followed() {
	let project = moved();
	installed(&project, &["--config", MOVED]);
	fs::rename(
		project.root().join(MOVED),
		project.root().join("check.toml"),
	)
	.expect("not moved");
	project.git(&["add", "--all"]);
	let told = project.git_end(&["commit", "--message", "back"]);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	assert!(told.error.contains("the git hooks name dx/check.toml"));

	assert_ne!(commit(&project, CONFLICT).code, Some(0_i32));
	assert_plain_install_keeps_the_path(&project);
	installed(&project, &["--config", "check.toml"]);
	let script = project.read(".git/hooks/pre-commit");
	assert!(!script.contains(MOVED), "{script}");
}

#[test]
fn a_plain_install_on_a_branch_without_the_file_keeps_the_path() {
	let project = Project::new(&[("check.toml", OTHER), ("data.txt", "fine\n")]);
	project.git(&["branch", "older"]);
	project.write(MOVED, SETTING);
	project.commit();
	installed(&project, &["--config", MOVED]);
	project.git(&["switch", "--quiet", "older"]);

	assert_plain_install_keeps_the_path(&project);

	project.git(&["switch", "--quiet", "main"]);
	assert_ne!(commit(&project, CONFLICT).code, Some(0_i32));
}

#[test]
fn a_plain_install_keeps_the_file_the_hooks_read() {
	let project = moved();
	installed(&project, &["--config", MOVED]);
	project.write("check.toml", OTHER);

	let told = project.check(&["hook", "install"]);

	assert_eq!((told.code, told.error.as_str()), (Some(0_i32), ""));
	assert!(project.read(".git/hooks/pre-commit").contains(MOVED));
	installed(&project, &["--config", "check.toml"]);
	assert!(!project.read(".git/hooks/pre-commit").contains(MOVED));
}

#[test]
fn a_file_the_hooks_read_that_is_gone_is_told() {
	let project = moved();
	installed(&project, &["--config", MOVED]);
	fs::create_dir_all(project.root().join("cfg")).expect("no folder");
	project.git(&["mv", MOVED, "cfg/check.toml"]);
	project.git(&["commit", "--quiet", "--no-verify", "--message", "move"]);

	for argument_list in [
		["hook", "status"].as_slice(),
		&["doctor"],
		&["hook", "install"],
	] {
		let told = project.check(argument_list);
		assert_eq!(told.code, Some(0_i32), "{told:?}");
		let text = [told.output.as_str(), &told.error].concat();
		for expected in [
			"removed dx/check.toml, nothing would be judged",
			"moved? check hook install --config cfg/check.toml",
		] {
			assert!(text.contains(expected), "{argument_list:?} {told:?}");
		}
	}
	let refused = commit(&project, "new\n");
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
	installed(&project, &["--config", "cfg/check.toml"]);
	assert_eq!(commit(&project, "new\n").code, Some(0_i32));
}

#[test]
fn a_file_of_the_nix_store_is_not_written_in_a_hook() {
	let project = moved();
	let stored = env::split_paths(&env::var_os("PATH").expect("no PATH"))
		.map(|folder| folder.join("git"))
		.find_map(|program| program.canonicalize().ok())
		.expect("no git");
	assert!(stored.starts_with("/nix/store"), "{stored:?}");

	let refused = project.check(&["hook", "install", "--config", stored.to_str().unwrap()]);

	assert_eq!(refused.code, Some(78_i32), "{refused:?}");
	assert!(refused.error.contains("is in the nix store"), "{refused:?}");
	assert!(!project.root().join(".git/hooks/pre-commit").exists());
}
