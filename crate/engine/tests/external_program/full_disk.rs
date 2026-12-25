use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use capture::{Call, Capture as _, Captured, System};

use crate::project::{Project, engine_program};
use crate::word::word_project;

const FULL_DISK: &str = "ulimit -f 0; trap '' XFSZ; exec \"$@\"";
const FULL_OUTPUT: &str = "exec \"$@\" >/dev/full";

fn wrapped(project: &Project, launcher: &str, argument_list: &[&str]) -> Captured {
	let engine = project.call(argument_list);
	let call = engine
		.env_list()
		.iter()
		.fold(
			Call::new("bash", project.root()).env_clear(),
			|known, entry| known.env(&entry.name, entry.value.clone().unwrap_or_default()),
		)
		.argument_list(["-c", launcher, "bash"])
		.argument(engine_program())
		.argument_list(argument_list);
	System.run(&call).unwrap()
}

#[test]
fn log_folder_that_refuses_writes_is_told_and_never_green() {
	let project = word_project();
	project.write("a.txt", "bad\n");
	assert_eq!(project.code(&["run"]), 1_i32);
	let log = project.path("tmp/check-1000/log");
	fs::set_permissions(&log, Permissions::from_mode(0o555)).unwrap();

	let captured = project.check(&["run", "force"]);
	fs::set_permissions(&log, Permissions::from_mode(0o755)).unwrap();

	assert!(!captured.passed());
	let shown = project.masked(&captured);
	assert!(shown.contains("error: "), "{shown}");
	assert!(shown.contains("permission denied"), "{shown}");
}

#[test]
fn output_that_cannot_be_written_is_never_green() {
	let project = word_project();
	project.write("a.txt", "good\n");

	for argument_list in [
		["run"].as_slice(),
		["run", "json"].as_slice(),
		["run", "plan"].as_slice(),
		["run", "plan", "json"].as_slice(),
	] {
		let captured = wrapped(&project, FULL_OUTPUT, argument_list);
		assert!(
			!captured.passed(),
			"{argument_list:?} {error}",
			error = captured.error_text()
		);
	}
}

#[test]
fn failure_on_a_full_disk_stays_red() {
	let project = word_project();
	project.write("a.txt", "bad\n");

	let captured = wrapped(&project, FULL_DISK, &["run"]);

	assert!(!captured.passed());
	assert!(!captured.text().contains("OK "), "{captured:?}");
	assert_eq!(project.code(&["run"]), 1_i32);
}

#[test]
fn pass_on_a_full_disk_is_never_stored_as_something_else() {
	let project = word_project();
	project.write("a.txt", "good\n");
	drop(wrapped(&project, FULL_DISK, &["run"]));

	project.write("a.txt", "bad\n");
	assert_eq!(project.code(&["run"]), 1_i32);
	project.write("a.txt", "good\n");
	assert_eq!(project.code(&["run"]), 0_i32);
}
