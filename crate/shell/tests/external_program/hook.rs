use std::fs;
use std::path::Path;

use crate::hook_sandbox::{HookSandbox, value, write_hook};

const BACKGROUND_PROCESS: &str = "
while [ -e block ]; do
	echo noise
	echo noise >&2
	sleep 0.01
done &
export ONE=1 TWO=2
";

#[test]
fn process_that_outlives_the_hook_neither_blocks_nor_writes_into_a_value() {
	let sandbox = HookSandbox::new();
	let root = sandbox.add_root("repo");
	let block = root.join("block");
	fs::write(&block, "").unwrap();
	write_hook(&root, BACKGROUND_PROCESS);
	let env = sandbox.build(&root).unwrap();
	assert!(block.exists());
	fs::remove_file(block).unwrap();
	assert_eq!(value(&env, "ONE"), Path::new("1"));
	assert_eq!(value(&env, "TWO"), Path::new("2"));
	assert!(!format!("{env:?}").contains("noise"));
}

#[test]
fn failed_hook_is_named_with_its_code_and_reason() {
	let sandbox = HookSandbox::new();
	let root = sandbox.add_root("repo");
	write_hook(
		&root,
		"echo start\necho 'error: harmless' >&2\necho 'database is missing' >&2\nexit 7\n",
	);
	let error = sandbox.build(&root).unwrap_err();
	assert_eq!(
		error.message,
		"the shell hook failed with code 7: database is missing"
	);
	assert_eq!(error.output, "start\nerror: harmless\ndatabase is missing");
	assert_eq!(sandbox.cached(&root), None);
}

#[test]
fn hook_that_leaves_the_shell_early_is_an_error() {
	let sandbox = HookSandbox::new();
	let root = sandbox.add_root("repo");
	write_hook(&root, "exit 0\n");
	let error = sandbox.build(&root).unwrap_err();
	assert!(error.message.starts_with("the shell hook ended"), "{error}");
}

#[test]
fn folder_made_by_the_hook_moves_to_the_temporary_folder_of_the_reader() {
	let sandbox = HookSandbox::new();
	let root = sandbox.add_root("repo");
	write_hook(&root, "export OWN=\"$TMPDIR/own\"\n");
	let env = sandbox.build(&root).unwrap();
	assert_eq!(value(&env, "OWN"), sandbox.path("run/own"));
}
