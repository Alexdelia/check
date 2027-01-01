use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use capture::Captured;

use crate::test_support::{ShellSandbox, environment};
use crate::work_folder::WorkFolder;

#[test]
fn folder_is_private_and_holds_a_repository_only_without_git() {
	let sandbox = ShellSandbox::new();
	let work = WorkFolder::create(&sandbox.request("key")).unwrap();
	let mode = fs::metadata(work.path()).unwrap().permissions().mode();
	assert_eq!(mode & 0o777, 0o700);
	let file = fs::metadata(work.environment()).unwrap();
	assert_eq!(file.permissions().mode() & 0o777, 0o600);
	assert!(work.git().join("HEAD").is_file());
	assert_eq!(work.git_folder(sandbox.root()).own, work.git());
	let entry = sandbox.root().join(".git");
	fs::create_dir_all(&entry).unwrap();
	let other = WorkFolder::create(&sandbox.request("other")).unwrap();
	assert!(!other.git().exists());
	assert_eq!(other.git_folder(sandbox.root()).own, entry);
}

#[test]
fn environment_of_an_earlier_run_is_never_read() {
	let sandbox = ShellSandbox::new();
	let request = sandbox.request("key");
	let work = WorkFolder::create(&request).unwrap();
	fs::write(work.environment(), "OLD=1").unwrap();
	assert_eq!(work.printed(), None, "the program was never started");
	let next = WorkFolder::create(&request).unwrap();
	fs::remove_file(next.environment()).unwrap();
	assert_eq!(next.printed().unwrap(), b"");
	fs::create_dir_all(work.environment()).unwrap();
	drop(WorkFolder::create(&request).unwrap_err());
}

#[test]
fn output_comes_from_the_files_behind_what_bash_says() {
	let sandbox = ShellSandbox::new();
	let work = WorkFolder::create(&sandbox.request("key")).unwrap();
	fs::write(work.output(), "out").unwrap();
	fs::write(work.error(), "err").unwrap();
	let captured = work.captured(Captured {
		code: Some(3_i32),
		stderr: b"bash ".to_vec(),
		stdout: b"o ".to_vec(),
	});
	assert_eq!(captured.code, Some(3_i32));
	assert_eq!(captured.error_text(), "bash err");
	assert_eq!(captured.text(), "o out");
}

#[test]
fn folder_of_the_shell_counts_only_inside_of_the_own_one() {
	let sandbox = ShellSandbox::new();
	let work = WorkFolder::create(&sandbox.request("key")).unwrap();
	let inside = work.path().join("nix-shell.1");
	let shell = environment(&[("TMPDIR", inside.to_str().unwrap())]);
	assert_eq!(
		work.temporary_list(&shell),
		[work.path().to_path_buf(), inside]
	);
	let outside = environment(&[("TMPDIR", "/tmp")]);
	assert_eq!(work.temporary_list(&outside), [work.path()]);
}
