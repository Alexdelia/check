use std::path::PathBuf;

use shell::ShellEnv;

use crate::hook_sandbox::{HookSandbox, value, write_hook};

const GIT_HOOK: &str = "
export COMMON=\"$(git rev-parse --path-format=absolute --git-common-dir)\"
export OWN=\"$(git rev-parse --absolute-git-dir)\"
export RELATIVE=\"$(git rev-parse --git-common-dir)\"
export TOP=\"$(git rev-parse --show-toplevel)\"
";

fn folder_list(env: &ShellEnv) -> [PathBuf; 4] {
	["COMMON", "OWN", "RELATIVE", "TOP"].map(|name| value(env, name).to_path_buf())
}

#[test]
fn every_worktree_reads_what_it_would_have_built() {
	let sandbox = HookSandbox::new();
	let main = sandbox.add_root("main");
	write_hook(&main, GIT_HOOK);
	sandbox.git(&main, &["init", "--quiet"]);
	sandbox.git(&main, &["add", "."]);
	sandbox.git(&main, &["commit", "--quiet", "--message=one"]);
	let [one, two] = ["one", "two"].map(|name| {
		sandbox.git(
			&main,
			&[
				"worktree",
				"add",
				"--quiet",
				"--detach",
				&format!("../{name}"),
			],
		);
		sandbox.path(name)
	});
	let built = folder_list(&sandbox.build(&two).unwrap());
	assert_eq!(built[1], main.join(".git/worktrees/two"));
	sandbox.forget();
	drop(sandbox.build(&main).unwrap());
	assert_eq!(sandbox.cached(&two), None);
	drop(sandbox.build(&one).unwrap());
	assert_eq!(folder_list(&sandbox.cached(&two).unwrap()), built);
	let git = main.join(".git");
	assert_eq!(
		folder_list(&sandbox.cached(&main).unwrap()),
		[git.clone(), git.clone(), git, main]
	);
}

#[test]
fn snapshot_below_another_repository_is_its_own_worktree() {
	let sandbox = HookSandbox::new();
	let outer = sandbox.add_root("outer");
	sandbox.git(&outer, &["init", "--quiet"]);
	for name in ["outer/one", "alone"] {
		let root = sandbox.add_root(name);
		write_hook(&root, GIT_HOOK);
		let git = root.join(".git");
		let expected = [git.clone(), git.clone(), git, root.clone()];
		assert_eq!(folder_list(&sandbox.build(&root).unwrap()), expected);
		let other = sandbox.add_root("other");
		let env = sandbox.cached(&other).unwrap();
		assert_eq!(folder_list(&env)[3], other);
		sandbox.forget();
	}
}
