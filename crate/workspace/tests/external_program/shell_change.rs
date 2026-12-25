use workspace::Workspace;

use crate::sandbox::{PLAIN, SHELL, Sandbox, worktree};

fn on_a_branch(behavior: &str) -> Sandbox {
	let sandbox = Sandbox::with_shell(behavior);
	sandbox.run(&["checkout", "--quiet", "-b", "side"]);
	sandbox
}

fn opened(sandbox: &Sandbox) -> Workspace {
	sandbox.ready(&worktree())
}

#[test]
fn edit_outside_of_the_shell_files_does_not_change_the_shell() {
	let sandbox = on_a_branch("export MARK=one");
	sandbox.write("a.txt", "a");

	assert!(!opened(&sandbox).shell_changed);
}

#[test]
fn edited_shell_file_changes_the_shell_unless_the_environment_is_equal() {
	let sandbox = on_a_branch("export MARK=\"$(head -n 1 flake.nix)\"");
	sandbox.write("flake.nix", "{ }\ncomment\n");
	assert!(opened(&sandbox).shell_changed, "the base was never built");

	sandbox.write("flake.nix", "{ }\n");
	assert!(!opened(&sandbox).shell_changed);
	sandbox.write("flake.nix", "{ }\ncomment\n");
	assert!(!opened(&sandbox).shell_changed, "same environment");
	sandbox.write("flake.nix", "{ a }\n");
	assert!(opened(&sandbox).shell_changed, "another environment");
}

#[test]
fn shell_that_fails_or_another_attribute_or_a_first_shell_is_a_change() {
	let failing = on_a_branch("exit 1");
	failing.write("flake.nix", "{ a }\n");
	assert!(opened(&failing).shell_changed);

	let attribute = on_a_branch("export MARK=\"$*\"");
	drop(opened(&attribute));
	attribute.write(
		"check.toml",
		&SHELL.replace("nix = true", "nix = true\nattribute = \"other\""),
	);
	assert!(opened(&attribute).shell_changed);

	let removed = on_a_branch("export MARK=one");
	removed.write("check.toml", PLAIN);
	assert!(opened(&removed).shell_changed);
	removed.commit("no shell");
	removed.run(&["branch", "--force", "main"]);
	removed.write("check.toml", SHELL);
	assert!(opened(&removed).shell_changed);
}

#[test]
fn shell_that_is_off_never_changes() {
	let mut sandbox = on_a_branch("export MARK=one");
	sandbox.set("CHECK_SHELL", "off");
	sandbox.write("flake.nix", "{ a }\n");

	assert!(!opened(&sandbox).shell_changed);
}
