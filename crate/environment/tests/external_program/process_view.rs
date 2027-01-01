use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use capture::{Call, Capture as _, System};
use setting::Check;

use crate::sandbox::{Sandbox, command, real_program, real_search_path};

#[test]
fn process_holds_only_what_was_built() {
	let mut sandbox = Sandbox::new();
	sandbox.set("PATH", real_search_path());
	sandbox.set("API_TOKEN", "hunter2");
	sandbox.set("OWN_ODD", OsStr::from_bytes(b"\xff\n\xfe"));
	let mut check = command(&["env"]);
	check.pass_env_list = vec!["OWN_*".to_owned()];
	let captured = sandbox.run(&check, &["env", "-0"]);
	let entry_list: Vec<&[u8]> = captured.stdout.split(|byte| *byte == 0).collect();
	assert!(entry_list.contains(&b"OWN_ODD=\xff\n\xfe".as_slice()));
	assert!(entry_list.contains(&b"CHECK_HOOK=1".as_slice()));
	assert!(
		!captured
			.stdout
			.windows(7)
			.any(|window| window == b"hunter2")
	);
}

#[test]
fn every_variable_of_a_running_hook_is_kept_out() {
	let mut sandbox = Sandbox::new();
	sandbox.set("PATH", real_search_path());
	let call = Call::new(real_program("git"), &sandbox.root)
		.argument_list(["rev-parse", "--local-env-vars"]);
	let captured = System.run(&call).unwrap();
	assert!(captured.passed(), "{text}", text = captured.error_text());
	let text = captured.text();
	assert!(text.lines().any(|name| name == "GIT_DIR"));
	for name in text.lines() {
		sandbox.set(name, "/hook");
	}
	let mut check = command(&["env"]);
	check.pass_env_list = vec!["GIT_*".to_owned()];
	let seen = sandbox.run(&check, &["env"]).text();
	for name in text.lines() {
		assert!(
			!seen
				.lines()
				.any(|line| line.split_once('=').is_some_and(|(held, _)| held == name)),
			"{name}"
		);
	}
}

#[test]
fn git_reads_the_configuration_of_the_user_only_with_its_home() {
	let mut sandbox = Sandbox::new();
	sandbox.set("PATH", real_search_path());
	drop(sandbox.write("home/.gitconfig", "[user]\n\tname = somebody\n"));
	let argv = ["git", "config", "--get", "user.name"];
	let check = command(&["git"]);
	let private = Check {
		env_map: BTreeMap::from([("HOME".to_owned(), "{tmp}".to_owned())]),
		..command(&["git"])
	};
	assert_eq!(sandbox.run(&private, &argv).code, Some(1_i32));
	assert_eq!(sandbox.run(&check, &argv).text(), "somebody");
	let before = sandbox.part(&check, "home .gitconfig");
	drop(sandbox.write("home/.gitconfig", "[user]\n\tname = another\n"));
	assert_ne!(sandbox.part(&check, "home .gitconfig"), before);
}
