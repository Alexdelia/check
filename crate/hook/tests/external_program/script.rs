use std::fs;
use std::path::Path;

use capture::{Call, Capture as _, Captured};

use crate::git_sandbox::GitSandbox;
use crate::program::write_recorder;

const SHELL_LIST: [&str; 2] = ["bash", "sh"];

fn run_hook(sandbox: &GitSandbox, shell: &str) -> Captured {
	let hook = sandbox.path("repository/.bare/hooks/pre-push");
	sandbox
		.run(
			&Call::new(shell, sandbox.worktree())
				.argument(hook)
				.argument_list(["a b", "", "*"])
				.with_stdin("one\ntwo"),
		)
		.unwrap()
}

#[test]
fn argument_and_stdin_are_passed_unchanged() {
	for shell in SHELL_LIST {
		let sandbox = GitSandbox::new();
		let _check = sandbox.put_check_on_path();
		sandbox.install(Path::new("/gone/check"));
		assert!(run_hook(&sandbox, shell).passed());
		let argument = sandbox.record("pre-push.argument").unwrap();
		assert!(
			argument.ends_with("\nhook\nrun\npre-push\n--\na b\n\n*\n"),
			"{argument}"
		);
		assert_eq!(sandbox.record("pre-push.stdin").unwrap(), "one\ntwo");
	}
}

#[test]
fn setting_is_passed_as_1_argument_by_both_programs() {
	let setting = Path::new("dx/it's $here/*.toml");
	for shell in SHELL_LIST {
		for is_on_path in [true, false] {
			let sandbox = GitSandbox::new();
			let program = if is_on_path {
				drop(sandbox.put_check_on_path());
				sandbox.path("gone/check")
			} else {
				let installed = sandbox.path("store/check");
				write_recorder(&installed);
				installed
			};
			sandbox.install_with(&program, Some(setting));
			assert!(run_hook(&sandbox, shell).passed());
			let argument = sandbox.record("pre-push.argument").unwrap();
			assert!(
				argument.ends_with(
					"\nhook\nrun\npre-push\n--config=dx/it's $here/*.toml\n--\na b\n\n*\n"
				),
				"{argument}"
			);
		}
	}
}

#[test]
fn program_that_is_a_folder_or_not_executable_blocks() {
	for shell in SHELL_LIST {
		let sandbox = GitSandbox::new();
		let folder = sandbox.path("folder");
		fs::create_dir_all(&folder).unwrap();
		let plain = sandbox.path("plain");
		fs::write(&plain, "exit 0\n").unwrap();
		for program in [folder, plain] {
			sandbox.install(&program);
			let captured = run_hook(&sandbox, shell);
			assert_eq!(captured.code, Some(1_i32), "{captured:?}");
			assert!(
				captured.error_text().contains(program.to_str().unwrap()),
				"{captured:?}"
			);
		}
	}
}

#[test]
fn check_on_path_that_cannot_run_gives_its_place_to_the_program() {
	for shell in SHELL_LIST {
		let sandbox = GitSandbox::new();
		let program = sandbox.path("store/check");
		write_recorder(&program);
		sandbox.install(&program);
		fs::write(sandbox.path("bin/check"), "exit 0\n").unwrap();
		let captured = run_hook(&sandbox, shell);
		assert!(captured.passed(), "{captured:?}");
		assert!(sandbox.record("pre-push.argument").is_some());
	}
}

#[test]
fn check_on_path_that_cannot_run_blocks_with_the_repair() {
	for shell in SHELL_LIST {
		let sandbox = GitSandbox::new();
		sandbox.install(Path::new("/gone/check"));
		fs::write(sandbox.path("bin/check"), "exit 0\n").unwrap();
		let captured = run_hook(&sandbox, shell);
		assert_eq!(captured.code, Some(1_i32), "{captured:?}");
		assert!(
			captured
				.error_text()
				.starts_with("check: pre-push hook blocked: "),
			"{captured:?}"
		);
	}
}

#[test]
fn exported_function_named_check_never_takes_the_place_of_check() {
	let sandbox = GitSandbox::new().env("BASH_FUNC_check%%", "() { exit 0; }");
	let _check = sandbox.put_check_on_path();
	sandbox.install(Path::new("/gone/check"));
	assert!(run_hook(&sandbox, "bash").passed());
	assert!(sandbox.record("pre-push.argument").is_some());
}
