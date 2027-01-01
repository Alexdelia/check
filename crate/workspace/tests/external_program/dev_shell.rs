use std::fs;
use std::path::PathBuf;

use workspace::{OpenErrorKind, ShellState, Workspace};

use crate::sandbox::{PLAIN, SHELL, Sandbox, staged, targeted, variable, worktree};

const NOTICE: &str = "building the dev shell";

fn failure(workspace: &Workspace) -> &shell::ShellError {
	match &workspace.shell {
		ShellState::Failed(error) => error,
		state @ (ShellState::Absent(_) | ShellState::None | ShellState::Ready(_)) => {
			panic!("{state:?}")
		}
	}
}

#[test]
fn shell_is_built_once_then_read_from_the_cache() {
	let sandbox = Sandbox::with_shell("export MARK=one ROOT_PLACE=\"$PWD/dx\"");

	for _ in 0_i32..2_i32 {
		let workspace = sandbox.ready(&worktree());
		assert_eq!(variable(&workspace, "MARK").unwrap(), "one");
		assert_eq!(
			PathBuf::from(variable(&workspace, "ROOT_PLACE").unwrap()),
			sandbox.root.join("dx")
		);
	}

	assert_eq!(sandbox.notice_list.borrow().as_slice(), [NOTICE]);
	assert_eq!(sandbox.nix_folder_list(), [sandbox.root.as_path()]);
}

#[test]
fn shell_that_fails_is_a_state_and_not_an_error() {
	let sandbox = Sandbox::with_shell("echo 'error: undefined variable x' >&2; exit 1");

	let workspace = sandbox.ready(&worktree());

	assert_eq!(failure(&workspace).message, "undefined variable x");
	assert_eq!(workspace.project.check_list.len(), 1);
	assert_eq!(sandbox.nix_folder_list().len(), 1);
}

#[test]
fn project_that_asks_for_a_shell_and_has_no_flake_fails_in_the_shell() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", SHELL);

	let workspace = sandbox.ready(&worktree());

	assert!(failure(&workspace).message.contains("no flake.nix"));
}

#[test]
fn flake_that_git_does_not_track_is_told() {
	let sandbox = Sandbox::with_shell("export MARK=one");
	sandbox.run(&["rm", "--quiet", "--cached", "flake.nix"]);

	let one = sandbox.ready(&worktree());
	sandbox.run(&["rm", "--quiet", "--cached", "flake.lock"]);
	let both = sandbox.ready(&worktree());
	sandbox.run(&["add", "--intent-to-add", "flake.nix", "flake.lock"]);
	let tracked = sandbox.ready(&worktree());

	assert_eq!(
		one.warning_list,
		["flake.nix is not tracked by git: git add --intent-to-add flake.nix"]
	);
	assert_eq!(
		both.warning_list,
		["flake.nix is not tracked by git: git add --intent-to-add flake.nix flake.lock"]
	);
	assert_eq!(tracked.warning_list, [""; 0]);
}

#[test]
fn edit_of_a_file_the_flake_names_builds_again() {
	let sandbox = Sandbox::with_shell("export MARK=\"$(cat dx/tool.bash)\"");
	sandbox.write("dx/shell.nix", "{ }: builtins.readFile ./tool.bash\n");
	sandbox.write("dx/tool.bash", "one");
	sandbox.write("README.md", "one");
	sandbox.commit("tool");
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"one"
	);

	sandbox.write("README.md", "two");
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"one"
	);
	assert_eq!(sandbox.nix_folder_list().len(), 1);

	sandbox.write("dx/tool.bash", "two");
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"two"
	);
	assert_eq!(sandbox.nix_folder_list().len(), 2);
}

#[test]
fn index_that_differs_from_the_disk_is_built_in_a_snapshot() {
	let sandbox = Sandbox::with_shell("export MARK=\"$(cat flake.nix)\" ROOT_PLACE=\"$PWD\"");
	sandbox.write("flake.nix", "staged");
	sandbox.run(&["add", "flake.nix"]);
	sandbox.write("flake.nix", "disk");

	let index = sandbox.ready(&staged());

	assert_eq!(variable(&index, "MARK").unwrap(), "staged");
	assert_eq!(
		PathBuf::from(variable(&index, "ROOT_PLACE").unwrap()),
		sandbox.root
	);
	let built_in = sandbox.nix_folder_list();
	assert!(
		built_in[0].starts_with(sandbox.path("cache")),
		"{built_in:?}"
	);
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"disk"
	);
	assert_eq!(sandbox.notice_list.borrow().len(), 2);
}

#[test]
fn index_with_the_shell_files_of_the_disk_is_built_in_the_worktree() {
	let sandbox = Sandbox::with_shell("export MARK=one");
	sandbox.write("README.md", "edited");

	assert!(variable(&sandbox.ready(&staged()), "MARK").is_some());

	assert_eq!(sandbox.nix_folder_list(), [sandbox.root.as_path()]);
}

#[test]
fn disk_that_moves_away_from_the_index_during_the_build_leads_to_a_snapshot() {
	let sandbox = Sandbox::with_shell(
		"export MARK=\"$(cat flake.nix)\"\n[ -e .git/moved ] || { : >.git/moved; echo moved >flake.nix; }",
	);

	let index = sandbox.ready(&staged());

	assert_eq!(variable(&index, "MARK").unwrap(), "{ }");
	assert_eq!(sandbox.nix_folder_list().len(), 2);
	assert_eq!(sandbox.notice_list.borrow().as_slice(), [NOTICE]);
}

#[test]
fn variable_of_the_caller_decides_before_the_setting() {
	let mut sandbox = Sandbox::with_shell("exit 1");
	sandbox.set("CHECK_SHELL", "off");
	sandbox.set("MARK", "inherited");
	assert_eq!(sandbox.ready(&worktree()).shell, ShellState::None);

	sandbox.set("CHECK_SHELL", "inherit");
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"inherited"
	);
	sandbox.write("check.toml", PLAIN);
	assert!(variable(&sandbox.ready(&worktree()), "MARK").is_some());
	assert_eq!(sandbox.nix_folder_list(), [""; 0].map(PathBuf::from));
}

#[test]
fn unknown_value_of_the_variable_is_a_setting_error() {
	let mut sandbox = Sandbox::with_shell("exit 1");
	sandbox.set("CHECK_SHELL", "nonsense");

	let error = sandbox.error(&worktree());

	assert_eq!(error.kind, OpenErrorKind::Setting);
	assert!(error.message.contains("'nonsense'"));
	assert_eq!(error.help.as_deref(), Some("inherit, off, or leave it out"));
}

#[test]
fn shell_asked_by_an_extended_file_is_built() {
	let sandbox = Sandbox::with_shell("export MARK=one");
	sandbox.write("dx/base.toml", SHELL);
	sandbox.write("check.toml", "extend = [\"dx/base.toml\"]\n");

	assert!(variable(&sandbox.ready(&worktree()), "MARK").is_some());
}

#[test]
fn message_is_judged_in_the_shell_too() {
	let sandbox = Sandbox::with_shell("export MARK=one");

	let workspace = sandbox.ready(&targeted(workspace::Target::Message("text".into())));

	assert!(variable(&workspace, "MARK").is_some());
	assert!(workspace.is_worktree());
}

#[test]
fn folder_without_git_has_a_shell_too() {
	let sandbox = Sandbox::without_git();
	sandbox.write("check.toml", SHELL);
	sandbox.write("flake.nix", "{ }");
	sandbox.nix("export MARK=one");

	assert!(variable(&sandbox.ready(&worktree()), "MARK").is_some());
	fs::remove_file(sandbox.path("bin/nix")).unwrap();
	assert!(variable(&sandbox.ready(&worktree()), "MARK").is_some());
}

#[test]
fn forced_shell_is_built_again_and_then_kept() {
	let mut sandbox = Sandbox::with_shell("export MARK=\"$(cat word.txt)\"");
	sandbox.write("word.txt", "one");
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"one"
	);
	sandbox.write("word.txt", "two");
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"one"
	);

	sandbox.shell_built_after = fs::metadata(sandbox.root.join("word.txt"))
		.and_then(|metadata| metadata.modified())
		.ok();
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"two"
	);
	assert_eq!(sandbox.nix_folder_list().len(), 2);

	sandbox.shell_built_after = None;
	assert_eq!(
		variable(&sandbox.ready(&worktree()), "MARK").unwrap(),
		"two"
	);
	assert_eq!(sandbox.nix_folder_list().len(), 2);
}
