use std::fs;
use std::path::Path;

use hook::{HookDirectory, HookEvent};

use crate::git_sandbox::GitSandbox;
use crate::program::write_program;

#[test]
fn hook_of_a_repository_given_on_the_command_line_finds_its_directory() {
	let sandbox = GitSandbox::new();
	let _check = sandbox.put_check_on_path();
	drop(sandbox.git_passed(&sandbox.path(""), &["init", "--quiet", "dot"]));
	let (hooks, tree) = (sandbox.path("dot/.git/hooks"), sandbox.path("tree"));
	fs::create_dir_all(&tree).unwrap();
	write_program(&hooks.join("pre-commit"), "exit 0\n");
	drop(
		sandbox
			.find(&sandbox.path("dot"))
			.install(Path::new("/gone/check"), None)
			.unwrap(),
	);
	drop(sandbox.git_passed(
		&sandbox.path(""),
		&[
			"--git-dir=dot/.git",
			"--work-tree=tree",
			"commit",
			"--allow-empty",
			"--message=one",
		],
	));
	let argument = sandbox.record("pre-commit.argument").unwrap();
	assert_eq!(argument.lines().nth(1), tree.to_str());
	let repository = sandbox.record("pre-commit.repository").unwrap();
	let (git_directory, work_tree) = repository.trim_end().split_once('\n').unwrap();
	let running = sandbox
		.env("GIT_DIR", git_directory)
		.env("GIT_WORK_TREE", work_tree);
	drop(HookDirectory::find(&running, &tree).unwrap_err());
	let directory = HookDirectory::find_running(&running, &tree).unwrap();
	assert_eq!(directory.path(), hooks);
	assert_eq!(
		directory.legacy(HookEvent::PreCommit),
		Some(hooks.join("pre-commit.legacy"))
	);
}
