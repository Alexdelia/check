use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use crate::hook_sandbox::{HookSandbox, value, write_hook};

const BACKGROUND_PROCESS: &str = "
while [ -e block ]; do
	((SECONDS < 30)) || rm block
	echo noise
	echo noise >&2
	sleep 0.01
done &
export ONE=1 TWO=2
";

const GIT_HOOK_INSTALL: &str = "
export HOOK=\"$(git rev-parse --path-format=absolute --git-path hooks)\"
echo exit 1 >\"$HOOK/pre-commit\"
";

const STDENV: &str = "
export outputs=out out=\"$PWD/outputs/out\"
export NIX_CFLAGS_COMPILE=\" -frandom-seed=$(printf %.10s \"$(cksum <<<\"$PWD\")abcdefghij\" | tr ' ' a)\"
export NIX_LDFLAGS=\"-rpath $PWD/outputs/out/lib -L/s/lib\"
export NIX_ENFORCE_PURITY=\"$PWD\" XDG_DATA_DIRS=\"/s/$RANDOM\"
export TEXT=$'a\\nb='\"$PWD\"$'/x\\n'
PATH=\"$PWD/bin:$PATH\"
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

#[test]
fn git_hook_written_by_the_shell_never_lands_in_the_repository() {
	for (name, known) in [("new", ""), ("before 2.31", "unset GIT_CONFIG_COUNT\n")] {
		let sandbox = HookSandbox::new();
		let root = sandbox.add_root("repo");
		sandbox.git(&root, &["init", "--quiet"]);
		write_hook(&root, &format!("{known}{GIT_HOOK_INSTALL}"));
		let env = sandbox.build(&root).unwrap();
		assert!(!root.join(".git/hooks/pre-commit").exists(), "{name}");
		assert_eq!(value(&env, "HOOK"), root.join(".git/hooks"), "{name}");
		assert!(!format!("{env:?}").contains("key.tmp"), "{name}");
		for variable in ["GIT_CONFIG_COUNT", "GIT_CONFIG_PARAMETERS"] {
			assert!(
				!env.variable_map.contains_key(OsStr::new(variable)),
				"{name}: {variable}"
			);
		}
	}
}

#[test]
fn clones_in_2_folders_give_the_same_environment() {
	let sandbox = HookSandbox::new();
	let env_list = ["one", "two of them"].map(|name| {
		let root = sandbox.add_root(name);
		write_hook(&root, STDENV);
		let env = sandbox.build(&root).unwrap();
		sandbox.forget();
		assert!(format!("{env:?}").contains(root.to_str().unwrap()));
		env.rebased(&root, Path::new("/moved"))
	});
	assert_eq!(value(&env_list[0], "TEXT"), Path::new("a\nb=/moved/x\n"));
	assert_eq!(env_list[0], env_list[1]);
}
