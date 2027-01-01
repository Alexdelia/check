use std::fs;
use std::path::Path;

use capture::{Call, Capture as _, System};
use setting::Kind;
use shell::ShellEnv;

use crate::sandbox::{Sandbox, command, real_program, real_search_path};

fn git(sandbox: &Sandbox, directory: &Path, argument_list: &[&str]) {
	let call = Call::new(real_program("git"), directory)
		.argument_list(["-c", "user.name=me", "-c", "user.email=me@example.org"])
		.argument_list(argument_list.iter().copied())
		.env_clear()
		.env("GIT_CONFIG_GLOBAL", "/dev/null")
		.env("GIT_CONFIG_NOSYSTEM", "1")
		.env("HOME", sandbox.path("home"))
		.env("PATH", real_search_path());
	let captured = System.run(&call).unwrap();
	assert!(captured.passed(), "{text}", text = captured.error_text());
}

#[test]
fn linked_worktree_gives_the_same_parts() {
	let mut sandbox = Sandbox::new();
	let main = sandbox.path("root");
	git(&sandbox, &main, &["init", "--quiet"]);
	drop(sandbox.script("root/dx/tool", ". \"${0%/*}/lib\"; echo \"$DX_DIR\""));
	drop(sandbox.write("root/dx/lib", "true"));
	git(&sandbox, &main, &["add", "."]);
	git(&sandbox, &main, &["commit", "--quiet", "--message", "one"]);
	git(&sandbox, &main, &["worktree", "add", "--quiet", "../other"]);
	sandbox.set("PATH", real_search_path());
	let mut check = command(&["tool"]);
	check.pass_env_list = vec!["OWN_PLACE".to_owned()];
	if let Kind::Command(tool) = &mut check.kind {
		tool.program_list = vec!["git".to_owned(), "bash".to_owned()];
	}
	let mut part_map_list = Vec::new();
	for name in ["root", "other"] {
		let root = sandbox.path(name);
		sandbox.root.clone_from(&root);
		sandbox.caller.directory.clone_from(&root);
		sandbox.set("OWN_PLACE", root.join("x"));
		sandbox.shell = Some(ShellEnv {
			path_list: vec![root.join("dx")],
			variable_map: [("DX_DIR".into(), root.join("dx").into())].into(),
			..ShellEnv::default()
		});
		part_map_list.push(sandbox.environment(&check).part_map);
		assert_eq!(
			Path::new(&sandbox.run(&check, &["tool"]).text()),
			root.join("dx")
		);
		for link in ["private/link/git", "private/link/bash"] {
			fs::remove_file(sandbox.path(link)).unwrap();
		}
	}
	assert_eq!(part_map_list[0], part_map_list[1]);
}
