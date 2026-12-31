use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use workspace::{OpenRequest, ShellState, Workspace};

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
	let mut sandbox = with_tool("export MARK=\"$(<mise.toml)\" TOKEN_COPY=\"$SECRET_TOKEN\"");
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
