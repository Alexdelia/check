use std::env;
use std::fs::{self, File};
use std::io::{self, ErrorKind};

use tempfile::TempDir;

use crate::test_support::{ScriptedCapture, environment_program};
use crate::{Call, Capture as _, Captured, System, replaced_by, replaced_into};

const NAME_SET_VARIABLE: &str = "test -v ONE && echo one; test -v HOME && echo home; echo end";

fn bash(script: &str) -> (TempDir, Call) {
	let directory = TempDir::new().unwrap();
	let call = Call::new("bash", directory.path()).argument_list(["-c", script]);
	(directory, call)
}

#[test]
fn output_and_exit_are_captured() {
	let (_directory, call) = bash("echo out; echo err >&2; exit 3");
	let captured = System.run(&call).unwrap();
	assert_eq!(captured.code, Some(3_i32));
	assert_eq!(captured.text(), "out");
	assert_eq!(captured.error_text(), "err");
}

#[test]
fn stdin_larger_than_a_pipe_is_echoed_whole() {
	let (_directory, call) = bash("cat");
	let byte_list = vec![b'x'; 1 << 20];
	let captured = System.run(&call.with_stdin(byte_list.clone())).unwrap();
	assert_eq!(captured.stdout, byte_list);
}

#[test]
fn child_closing_its_stdin_is_not_an_error() {
	let (_directory, call) = bash("exec 0<&-; echo done");
	let captured = System.run(&call.with_stdin(vec![b'x'; 1 << 20])).unwrap();
	assert_eq!(captured.text(), "done");
}

#[test]
fn environment_is_set_removed_and_cleared() {
	let (_directory, call) = bash(NAME_SET_VARIABLE);
	let set = call.clone().env("ONE", "1").env("HOME", "/home");
	assert_eq!(System.run(&set).unwrap().text(), "one\nhome\nend");
	let removed = set.env_remove("HOME");
	assert_eq!(System.run(&removed).unwrap().text(), "one\nend");
	let cleared = call.env_clear().env("PATH", env::var_os("PATH").unwrap());
	assert_eq!(System.run(&cleared).unwrap().text(), "end");
}

#[test]
fn missing_program_is_not_found() {
	let directory = TempDir::new().unwrap();
	let error = System
		.run(&Call::new("no-such-program-here", directory.path()))
		.unwrap_err();
	assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn process_stays_when_its_replacement_cannot_start() {
	let error = replaced_by(&Call::new("no-such-program-here", "/"));
	assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn scripted_capture_answers_by_argv_and_records_calls() {
	let capture = ScriptedCapture::default()
		.stdout(&["git", "status"], "clean")
		.code(&["git", "push"], 1_i32, "refused")
		.failure(&["nix"], ErrorKind::NotFound);
	let call = |argv: &[&str]| Call::new(argv[0], "/").argument_list(argv[1..].iter().copied());
	assert_eq!(
		capture.run(&call(&["git", "status"])).unwrap().text(),
		"clean"
	);
	assert_eq!(
		capture.run(&call(&["git", "push"])).unwrap(),
		Captured {
			code: Some(1_i32),
			stderr: b"refused".to_vec(),
			stdout: Vec::new(),
		}
	);
	assert_eq!(
		capture.run(&call(&["nix"])).unwrap_err().kind(),
		ErrorKind::NotFound
	);
	assert_eq!(
		capture.run(&call(&["other"])).unwrap_err().kind(),
		ErrorKind::NotFound
	);
	assert_eq!(capture.call_list().len(), 4);
}

#[test]
fn program_that_cannot_be_put_in_place_with_its_output_in_files_is_told() {
	let folder = TempDir::new().unwrap();
	let file = |name: &str| File::create(folder.path().join(name)).unwrap();

	let error = replaced_into(
		&Call::new("no-such-program-here", "/"),
		file("output"),
		file("error"),
	);

	assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn environment_program_writes_what_it_was_given() {
	let folder = TempDir::new().unwrap();
	let search_path = env::var_os("PATH").unwrap();
	let program = environment_program(folder.path(), &search_path).unwrap();
	let path = |name: &str| folder.path().join(name);
	let call = Call::new(&program, "/")
		.argument("_environment")
		.argument_list([path("output"), path("error")])
		.argument(&program)
		.argument("_environment")
		.argument(path("environment"))
		.env_clear()
		.env("ONE", "a\nb");

	fs::write(path("environment"), "").unwrap();
	let written = File::open(path("environment")).unwrap();

	assert!(System.run(&call).unwrap().passed());

	assert!(!path("environment").exists());
	let text = io::read_to_string(written).unwrap();
	assert!(text.split('\0').any(|line| line == "ONE=a\nb"), "{text:?}");
	let refused = environment_program(folder.path(), "".as_ref()).unwrap_err();
	assert_eq!(refused.kind(), ErrorKind::NotFound);
}
