use std::fs;
use std::path::Path;
use std::thread::scope;

use workspace::{Host, Opening, STORE_FOLDER, ShellState, open};

use crate::sandbox::{PLAIN, Sandbox, variable, worktree};

const MOVE_ONCE: &str = "export MARK=\"$(cat flake.nix)\"\n[ -e .git/moved ] || { : >.git/moved; ";

#[test]
fn flake_that_changes_while_it_is_built_is_built_again() {
	let sandbox = Sandbox::with_shell(&format!("{MOVE_ONCE} echo two >flake.nix; }}"));

	let workspace = sandbox.ready(&worktree());

	assert_eq!(variable(&workspace, "MARK").unwrap(), "two");
	assert_eq!(workspace.listing, workspace.disk().unwrap());
	assert_eq!(sandbox.nix_folder_list().len(), 2);
	assert_eq!(sandbox.notice_list.borrow().len(), 1);
}

#[test]
fn flake_that_never_stops_changing_ends_as_a_failed_shell() {
	let sandbox = Sandbox::with_shell("date +%N >>flake.nix");

	let workspace = sandbox.ready(&worktree());

	let ShellState::Failed(error) = workspace.shell else {
		panic!("the shell is ready");
	};
	assert!(error.message.contains("changed"), "{error}");
	assert_eq!(sandbox.nix_folder_list().len(), 3);
}

#[test]
fn file_edited_during_the_build_is_seen() {
	let sandbox = Sandbox::with_shell(&format!(
		"{MOVE_ONCE} sed -i 's/\"true\"/\"false\"/' check.toml; echo new >new.txt; }}"
	));

	let workspace = sandbox.ready(&worktree());

	assert!(
		workspace.project.check_list[0]
			.definition()
			.contains("false")
	);
	assert_eq!(workspace.listing, workspace.disk().unwrap());
	assert_eq!(sandbox.nix_folder_list().len(), 1);
}

#[test]
fn shell_that_fails_is_not_built_again_for_an_edit_elsewhere() {
	let sandbox = Sandbox::with_shell(&format!("{MOVE_ONCE} echo new >new.txt; }}\nexit 1"));

	let workspace = sandbox.ready(&worktree());

	assert_eq!(workspace.listing, workspace.disk().unwrap());
	assert_eq!(sandbox.nix_folder_list().len(), 1);
}

#[test]
fn error_that_an_edit_has_repaired_meanwhile_is_not_told() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", &format!("base = \"gone\"\n\n{PLAIN}"));
	sandbox.commit("first");
	let file = sandbox.root.join("check.toml");
	sandbox.capture.after(
		"refs/heads/gone^{commit}",
		Box::new(move || fs::write(&file, PLAIN).unwrap()),
	);

	assert_eq!(sandbox.ready(&worktree()).project.base, None);
}

#[test]
fn shell_built_for_another_opening_is_waited_for() {
	let sandbox = Sandbox::with_shell("export MARK=one; sleep 0.1");
	let cache = sandbox.host();
	let caller = &sandbox.caller;
	let capture = sandbox.capture;
	let running = &sandbox.running;

	scope(|threads| {
		for _ in 0_i32..3_i32 {
			let own_cache = cache.clone();
			drop(threads.spawn(move || {
				let host = Host {
					cache: own_cache,
					caller,
					capture,
					has_terminal: false,
					notice: &|_| {},
					pause: &|| Ok(()),
					running: running.clone(),
					shell_built_after: None,
					store: Path::new(STORE_FOLDER),
				};
				let Opening::Ready(ready) = open(&host, &worktree()).unwrap() else {
					panic!("pinned");
				};
				assert_eq!(variable(&ready, "MARK").unwrap(), "one");
			}));
		}
	});

	assert_eq!(sandbox.nix_folder_list().len(), 1);
}
