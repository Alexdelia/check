use std::env;
use std::fs::{self, Permissions};
use std::iter;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use workspace::{OpenRequest, Opening, ShellState, Workspace};

use crate::sandbox::{Sandbox, staged, variable, worktree};

const COMMAND: &str = "[shell]\ncommand = [\"tool\", \"exec\", \"--\"]\npass_env = [\"SECRET_*\"]\n\n[check.a]\ncommand = [\"true\"]\n";

fn failure(workspace: &Workspace) -> String {
	match &workspace.shell {
		ShellState::Failed(error) => error.message.clone(),
		state @ (ShellState::Absent(_) | ShellState::None | ShellState::Ready(_)) => {
			panic!("{state:?}")
		}
	}
}

fn full() -> OpenRequest {
	OpenRequest {
		is_full: true,
		..OpenRequest::default()
	}
}

fn with_tool(behavior: &str) -> Sandbox {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", COMMAND);
	sandbox.write("mise.toml", "one");
	sandbox.commit("first");
	sandbox.nix(behavior);
	let program = sandbox.path("bin/tool");
	let text = fs::read_to_string(sandbox.path("bin/nix")).unwrap();
	let own = text
		.replace("!= --command ]", "!= -- ]")
		.replace("export PATH=", "HELD=");
	fs::write(&program, own).unwrap();
	fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
	fs::remove_file(sandbox.path("bin/nix")).unwrap();
	sandbox
}

#[test]
fn command_is_asked_at_every_run_and_leaves_no_value_on_disk() {
	let mut sandbox = with_tool(
		"export MARK=\"$(<mise.toml)\" TOKEN_COPY=\"$SECRET_TOKEN\"\necho \"$SECRET_TOKEN\" >\"$TMPDIR/left\"",
	);
	sandbox.set("SECRET_TOKEN", "hunter2-of-the-test");
	sandbox.set("OTHER_TOKEN", "not-given");
	for expected in ["one", "two"] {
		sandbox.write("mise.toml", expected);
		let workspace = sandbox.ready(&worktree());
		assert_eq!(variable(&workspace, "MARK").unwrap(), expected);
		assert_eq!(
			variable(&workspace, "TOKEN_COPY").unwrap(),
			"hunter2-of-the-test"
		);
		assert_eq!(variable(&workspace, "OTHER_TOKEN"), None);
	}
	let index = sandbox.ready(&staged());
	assert_eq!(variable(&index, "MARK").unwrap(), "two");
	assert_eq!(sandbox.nix_folder_list(), vec![sandbox.root.clone(); 3]);
	assert_eq!(sandbox.notice_list.borrow().as_slice(), [""; 0]);
	assert_eq!(file_holding(&sandbox.path("cache"), b"hunter2"), [""; 0]);
}

fn file_holding(folder: &Path, wanted: &[u8]) -> Vec<String> {
	let holds = |path: &Path| {
		fs::read(path)
			.unwrap()
			.windows(wanted.len())
			.any(|part| part == wanted)
	};
	fs::read_dir(folder)
		.unwrap()
		.map(|entry| entry.unwrap().path())
		.flat_map(|path| {
			if path.is_dir() {
				file_holding(&path, wanted)
			} else {
				holds(&path)
					.then(|| path.display().to_string())
					.into_iter()
					.collect()
			}
		})
		.collect()
}

#[test]
fn tool_that_is_not_here_is_absent_and_fails_a_strict_run() {
	let mut sandbox = with_tool("");
	fs::remove_file(sandbox.path("bin/tool")).unwrap();

	let loose = sandbox.ready(&worktree());
	let ShellState::Absent(absent) = &loose.shell else {
		panic!("{state:?}", state = loose.shell);
	};
	assert_eq!(absent.program, "tool");
	assert_eq!(absent.needed_by, "[shell] command");
	assert!(!loose.is_strict);
	assert_eq!(
		failure(&sandbox.ready(&full())),
		"tool not found, [shell] command needs it"
	);

	sandbox.set("CI", "false");
	assert!(matches!(
		sandbox.ready(&worktree()).shell,
		ShellState::Absent(_)
	));
	sandbox.set("CI", "true");
	assert_eq!(
		failure(&sandbox.ready(&worktree())),
		"tool not found, [shell] command needs it (CI is set)"
	);
}

#[test]
fn tool_that_fails_is_never_replaced_by_the_plain_path() {
	let sandbox =
		with_tool("echo \"tool: error $PWD/.envrc is blocked\" >&2\nexport HELD=1\nexit 1");
	assert_eq!(
		failure(&sandbox.ready(&worktree())),
		"tool: error .envrc is blocked"
	);
	let silent = with_tool("exit 0");
	assert_eq!(
		failure(&silent.ready(&worktree())),
		"tool exec ended without starting the program it was given"
	);
}

#[test]
fn tool_that_adds_nothing_is_told() {
	let sandbox = with_tool("");
	assert_eq!(
		sandbox.ready(&worktree()).warning_list,
		["tool exec gave no program and no variable, the checks see this machine as it is"]
	);
}

#[test]
fn tool_that_is_active_already_gives_its_folder_again_and_is_not_idle() {
	let mut sandbox = with_tool("");
	let folder = sandbox.path("tool/bin");
	fs::create_dir_all(&folder).unwrap();
	let program = sandbox.path("bin/tool");
	let text = fs::read_to_string(&program).unwrap();
	let activating = text.replacen(
		'\n',
		&format!(
			"\nexport PATH='{folder}':\"$PATH\"\n",
			folder = folder.display()
		),
		1,
	);
	fs::write(&program, activating).unwrap();
	assert_eq!(sandbox.ready(&worktree()).warning_list, [""; 0]);
	let search_path = sandbox.caller.variable("PATH").unwrap().to_owned();
	let active =
		env::join_paths(iter::once(folder.clone()).chain(env::split_paths(&search_path))).unwrap();
	sandbox.set("PATH", active);
	assert_eq!(sandbox.ready(&worktree()).warning_list, [""; 0]);

	let pinned = folder.join("check");
	let _: u64 = fs::copy(sandbox.path("running/environment-program"), &pinned).unwrap();
	assert!(matches!(
		sandbox.open(&worktree()).unwrap(),
		Opening::Pinned(found) if found.program == pinned
	));
}

#[test]
fn variable_only_handed_through_is_nothing_the_tool_gave() {
	let mut sandbox = with_tool("");
	sandbox.set("SECRET_TOKEN", "hunter2");
	let workspace = sandbox.ready(&worktree());
	assert_eq!(variable(&workspace, "SECRET_TOKEN").unwrap(), "hunter2");
	assert_eq!(workspace.warning_list.len(), 1);
}

#[test]
fn tool_that_writes_into_the_repository_is_asked_once() {
	let sandbox = with_tool("echo started >>tool.log");
	drop(sandbox.ready(&worktree()));
	assert_eq!(sandbox.nix_folder_list().len(), 1);
	let failing = with_tool("echo started >>tool.log\nexit 1");
	assert_eq!(
		failure(&failing.ready(&worktree())),
		"tool exec failed with code 1"
	);
	assert_eq!(failing.nix_folder_list().len(), 1);
}

#[test]
fn file_the_definition_sources_changes_the_shell_and_is_told_when_it_is_edited() {
	let sandbox = with_tool("export MARK=one");
	sandbox.write("mise.toml", "[env]\n_.source = './dev/env.sh'\n");
	sandbox.write("dev/env.sh", "export MODE=lenient\n");
	sandbox.commit("source");
	sandbox.run(&["switch", "--quiet", "--create", "topic"]);
	assert!(!sandbox.ready(&worktree()).shell_changed);

	sandbox.write("dev/env.sh", "export MODE=strict\n");
	sandbox.run(&["add", "dev/env.sh"]);
	sandbox.write("dev/env.sh", "export MODE=lenient\n");
	assert_eq!(
		sandbox.ready(&staged()).warning_list,
		["dev/env.sh is edited: judged with the environment of the worktree"]
	);
	sandbox.write("dev/env.sh", "export MODE=strict\n");
	sandbox.commit("strict");
	assert!(sandbox.ready(&worktree()).shell_changed);
}

#[test]
fn new_definition_git_does_not_know_yet_changes_the_shell() {
	let sandbox = with_tool("export MARK=one");
	assert!(!sandbox.ready(&worktree()).shell_changed);
	sandbox.write("sub/.envrc", "export MODE=strict");
	assert!(sandbox.ready(&worktree()).shell_changed);
}

#[test]
fn folder_the_package_of_check_adds_is_no_folder_of_the_tool() {
	let mut sandbox = with_tool("");
	let folder = sandbox.path("bin");
	let search_path = env::var("PATH").unwrap();
	sandbox.set("CHECK_WRAPPER_PATH", "/own/git/bin");
	sandbox.set(
		"PATH",
		format!(
			"{folder}:{search_path}:/own/git/bin",
			folder = folder.display()
		),
	);
	let ready = sandbox.ready(&worktree());
	let ShellState::Ready(env) = &ready.shell else {
		panic!("{shell:?}", shell = ready.shell);
	};
	assert!(
		!env.path_list.contains(&PathBuf::from("/own/git/bin")),
		"{env:?}"
	);
}

#[test]
fn touched_definition_changes_the_shell_and_another_file_does_not() {
	let sandbox = with_tool("export MARK=one");
	sandbox.write("README.md", "edited");
	assert!(!sandbox.ready(&staged()).shell_changed);
	sandbox.write("mise.toml", "two");
	assert!(sandbox.ready(&worktree()).shell_changed);
}

#[test]
fn definition_edited_after_the_index_is_told() {
	let sandbox = with_tool("export MARK=one");
	let told = |request| sandbox.ready(&request).warning_list.join("\n");
	assert_eq!(told(staged()), "");
	sandbox.write("mise.toml", "two");
	assert_eq!(
		told(staged()),
		"mise.toml is edited: judged with the environment of the worktree"
	);
	assert_eq!(told(worktree()), "");
	sandbox.write(".envrc", "new");
	assert_eq!(
		told(staged()),
		".envrc mise.toml are edited: judged with the environment of the worktree"
	);
	sandbox.write(".gitignore", ".envrc\n");
	sandbox.run(&["add", "mise.toml", ".gitignore"]);
	assert_eq!(told(staged()), "");
}

#[test]
fn branch_that_changes_only_the_lock_file_of_a_tool_changes_the_shell() {
	let sandbox = with_tool("export MARK=one");
	sandbox.write("poetry.lock", "one");
	sandbox.commit("lock");
	sandbox.run(&["switch", "--quiet", "--create", "topic"]);
	assert!(!sandbox.ready(&worktree()).shell_changed);
	sandbox.write("poetry.lock", "two");
	sandbox.commit("update");
	assert!(sandbox.ready(&worktree()).shell_changed);
}

#[test]
fn variable_of_the_tool_itself_is_nothing_the_tool_gave() {
	let mut sandbox = with_tool("");
	sandbox.set("TOOL_ENV", "ci");
	let workspace = sandbox.ready(&worktree());
	assert_eq!(variable(&workspace, "TOOL_ENV").unwrap(), "ci");
	assert_eq!(workspace.warning_list.len(), 1);

	let giving = with_tool("export TOOL_ENV=team");
	assert_eq!(giving.ready(&worktree()).warning_list, [""; 0]);
}

#[test]
fn state_of_another_tool_reaches_the_command_only_when_it_is_named() {
	let mut sandbox = with_tool("export SEEN=\"${DIRENV_DIFF-none} ${DIRENV_CONFIG-none}\"");
	sandbox.set("DIRENV_CONFIG", "/etc/direnv");
	sandbox.set("DIRENV_DIFF", "state");
	for (pattern, expected) in [
		("DIRENV_*", "none /etc/direnv"),
		("DIRENV_DIFF", "state none"),
	] {
		sandbox.write("check.toml", &COMMAND.replace("SECRET_*", pattern));
		let workspace = sandbox.ready(&worktree());
		assert_eq!(variable(&workspace, "SEEN").unwrap(), expected);
	}
}
