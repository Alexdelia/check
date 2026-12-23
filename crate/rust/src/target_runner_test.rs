use std::ffi::OsString;

use capture::Call;

use crate::target_runner_call;

const FOLDER: (&str, &str) = ("CHECK_RUST_PROFILE_FOLDER", "/scratch/profile");

fn call(argument_list: &[&str], env_list: &[(&str, &str)]) -> Option<Call> {
	let list: Vec<OsString> = argument_list.iter().map(OsString::from).collect();
	target_runner_call(&list, &|name| {
		env_list
			.iter()
			.find(|entry| entry.0 == name)
			.map(|entry| entry.1.into())
	})
}

#[test]
fn outermost_test_process_writes_its_profile_in_a_folder_of_its_binary() {
	assert_eq!(
		call(&["/build/one-1", "--exact", "a::b"], &[FOLDER]),
		Some(
			Call::new("/build/one-1", ".")
				.argument_list(["--exact", "a::b"])
				.env("LLVM_PROFILE_FILE", "/scratch/profile/one-1/%4m.profraw")
				.env("CHECK_RUST_TEST_BINARY", "one-1")
		)
	);
}

#[test]
fn listing_writes_no_profile() {
	assert_eq!(
		call(&["/build/one-1", "--list", "--format", "terse"], &[FOLDER]),
		Some(
			Call::new("/build/one-1", ".")
				.argument_list(["--list", "--format", "terse"])
				.env("LLVM_PROFILE_FILE", "/dev/null")
				.env("CHECK_RUST_TEST_BINARY", "one-1")
		)
	);
}

#[test]
fn inner_process_keeps_the_folder_of_the_test_that_started_it() {
	assert_eq!(
		call(
			&["/build/two-1", "x"],
			&[FOLDER, ("CHECK_RUST_TEST_BINARY", "one-1")]
		),
		Some(Call::new("/build/two-1", ".").argument("x"))
	);
}

#[test]
fn without_coverage_the_program_is_started_as_it_is() {
	assert_eq!(
		call(&["/build/one-1", "x"], &[]),
		Some(Call::new("/build/one-1", ".").argument("x"))
	);
}

#[test]
fn no_program_gives_no_call() {
	assert_eq!(call(&[], &[FOLDER]), None);
}
