use std::fs;
use std::path::PathBuf;

use crate::attempt::Arrival;
use crate::build_failure::BuildFailure;
use crate::test_support::ShellSandbox;
use crate::{ShellError, ShellOrigin, ShellPlace, ShellRequest};

fn sandbox() -> ShellSandbox {
	let sandbox = ShellSandbox::new();
	fs::create_dir_all(sandbox.directory()).unwrap();
	sandbox
}

fn bad() -> ShellError {
	ShellError {
		help: Some("mend it".into()),
		is_absent: false,
		message: String::from("bad"),
		output: String::from("tail"),
		place: Some(ShellPlace {
			column: None,
			line: 4,
			path: PathBuf::from("dx/shell.nix"),
		}),
	}
}

fn of_definition() -> BuildFailure {
	BuildFailure {
		error: bad(),
		is_of_definition: true,
	}
}

fn seen_by_a_waiter(
	request: &ShellRequest<'_>,
	waiting: &ShellRequest<'_>,
	failure: &BuildFailure,
) -> Option<ShellError> {
	let first = Arrival::new(request).unwrap().turn().unwrap();
	first.begin();
	let waiter = Arrival::new(waiting).unwrap();
	first.end(Some(failure));
	waiter.turn().unwrap().shared_failure()
}

#[test]
fn every_waiter_gets_the_failure_and_a_later_process_does_not() {
	let sandbox = sandbox();
	let request = sandbox.request("key");
	let first = Arrival::new(&request).unwrap().turn().unwrap();
	assert_eq!(first.shared_failure(), None);
	first.begin();
	let waiter_list = [(); 2].map(|()| Arrival::new(&request).unwrap());
	first.end(Some(&of_definition()));
	for waiter in waiter_list {
		let turn = waiter.turn().unwrap();
		assert_eq!(turn.shared_failure(), Some(bad()));
		let late = Arrival::new(&request).unwrap();
		drop(turn);
		assert_eq!(late.turn().unwrap().shared_failure(), None);
	}
	let later = Arrival::new(&request).unwrap().turn().unwrap();
	assert_eq!(later.shared_failure(), None);
}

#[test]
fn failure_of_1_process_or_of_another_folder_is_not_shared() {
	let sandbox = sandbox();
	let request = sandbox.request("key");
	assert_eq!(
		seen_by_a_waiter(&request, &request, &BuildFailure::from(bad())),
		None
	);
	for waiting in [
		ShellRequest {
			origin: ShellOrigin::Flake(Some("ci")),
			..request
		},
		ShellRequest {
			root: sandbox.store(),
			..request
		},
	] {
		assert_eq!(seen_by_a_waiter(&request, &waiting, &of_definition()), None);
	}
	assert_eq!(
		seen_by_a_waiter(&request, &request, &of_definition()),
		Some(bad())
	);
}

#[test]
fn waiter_of_a_success_or_of_a_killed_process_gets_no_failure() {
	let sandbox = sandbox();
	let request = sandbox.request("key");
	for is_killed in [false, true] {
		let first = Arrival::new(&request).unwrap().turn().unwrap();
		first.begin();
		let waiter = Arrival::new(&request).unwrap();
		if is_killed {
			drop(first);
		} else {
			first.end(None);
		}
		assert_eq!(waiter.turn().unwrap().shared_failure(), None);
	}
}

#[test]
fn waiter_that_came_before_the_attempt_was_noted_gets_the_failure() {
	let sandbox = sandbox();
	let request = sandbox.request("key");
	let first = Arrival::new(&request).unwrap().turn().unwrap();
	let waiter = Arrival::new(&request).unwrap();
	first.begin();
	first.end(Some(&of_definition()));
	assert_eq!(waiter.turn().unwrap().shared_failure(), Some(bad()));
}
