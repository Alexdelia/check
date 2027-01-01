use std::env::join_paths;
use std::fs;
use std::os::unix::fs::symlink;

use crate::project::{Project, ended, program_on_path};

fn installed(project: &Project) {
	let ended = project.check(&["hook", "install"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
}

#[test]
fn hook_that_git_does_not_run_is_told_in_a_run_and_can_be_removed() {
	let project = Project::sample();
	installed(&project);
	project.git(&["config", "core.hooksPath", ".husky/_"]);
	for _ in 0_i32..2_i32 {
		let run = project.check(&["--full"]);
		assert_eq!(run.code, Some(0_i32), "{run:?}");
		assert!(
			run.error
				.contains("git runs no hook of check: core.hooksPath is '.husky/_'")
				|| run
					.output
					.contains("git runs no hook of check: core.hooksPath is '.husky/_'"),
			"{run:?}"
		);
	}
	let removed = project.check(&["hook", "uninstall"]);
	assert_eq!(removed.code, Some(0_i32), "{removed:?}");
	assert!(!project.root().join(".git/hooks/pre-commit").exists());
	let run = project.check(&["--full"]);
	assert!(!format!("{run:?}").contains("hooksPath"), "{run:?}");
}

#[test]
fn hook_folder_of_git_itself_is_taken_out_and_a_linked_worktree_is_judged() {
	let project = Project::sample();
	project.git(&["config", "core.hooksPath", ".git/hooks"]);
	let install = project.check(&["hook", "install"]);
	assert_eq!(install.code, Some(0_i32), "{install:?}");
	assert!(
		format!("{install:?}").contains("removed core.hooksPath"),
		"{install:?}"
	);
	let linked = project.outside("linked");
	let name = linked.to_str().expect("not text");
	project.git(&["worktree", "add", "--quiet", "-b", "other", name]);
	fs::write(
		linked.join("data.txt"),
		"<<<<<<< ours\n=======\n>>>>>>> theirs\n",
	)
	.expect("not written");
	let refused = ended(
		project
			.sandboxed(assert_cmd::Command::new("git"), &linked)
			.args(["commit", "--all", "--message", "red"]),
	);
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
}

#[test]
fn hook_names_the_entry_of_the_path_that_leads_to_the_program() {
	let project = Project::sample();
	let profile = project.outside("profile");
	fs::create_dir_all(&profile).expect("not created");
	symlink(
		assert_cmd::cargo::cargo_bin!("check"),
		profile.join("check"),
	)
	.expect("not linked");
	let path = join_paths([
		profile.clone(),
		program_on_path("git")
			.parent()
			.expect("no folder")
			.to_path_buf(),
		program_on_path("bash")
			.parent()
			.expect("no folder")
			.to_path_buf(),
	])
	.expect("not a path");
	let install = ended(
		project
			.command(&project.root())
			.args(["hook", "install"])
			.env("PATH", path),
	);
	assert_eq!(install.code, Some(0_i32), "{install:?}");
	let hook = project.read(".git/hooks/pre-commit");
	assert!(
		hook.contains(&format!(
			"program='{profile}/check'",
			profile = profile.display()
		)),
		"{hook}"
	);
}

#[test]
fn dev_shell_of_another_project_writes_no_hook() {
	let project = Project::sample();
	let foreign = project.outside("flake.nix");
	fs::write(&foreign, "{ }\n").expect("not written");
	let argument_list = [
		"hook",
		"install",
		"--for",
		foreign.to_str().expect("not text"),
	];
	let left = project.check(&argument_list);
	assert_eq!(left.code, Some(0_i32), "{left:?}");
	assert!(format!("{left:?}").contains("another project"), "{left:?}");
	assert!(!project.root().join(".git/hooks/pre-commit").exists());

	project.write("flake.nix", "{ }\n");
	let own = project.check(&argument_list);
	assert_eq!(own.code, Some(0_i32), "{own:?}");
	assert!(project.root().join(".git/hooks/pre-commit").exists());
}
