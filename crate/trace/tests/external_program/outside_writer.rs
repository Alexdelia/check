use std::thread;

use trace::Access;

use crate::project::Project;

const AWAITS: &str = "echo >started; while ! read -r line <late; do ((SECONDS < 20)) || exit 1; done 2>/dev/null; read -r line <late";
const WRITES: &str = "until [ -e started ]; do sleep 0.01; done; sleep 0.1; echo good >late";

#[test]
fn file_that_somebody_else_writes_while_the_command_waits_for_it_is_read() {
	let project = Project::with_supervisor();
	let trace = thread::scope(|scope| {
		let _writer = scope.spawn(|| assert!(project.passes(WRITES)));
		project.trace(&["-c", AWAITS])
	});
	let access = trace.access_map.get(&project.path("late"));
	assert_eq!(access, Some(&Access::Read));
}

#[test]
fn relative_name_is_another_file_in_another_folder() {
	let project = Project::with_supervisor();
	project.write("one/input", "a\n");
	project.write("two/other", "a\n");
	let look = "[ -e input ]; [ -e input ]";
	let trace = project.trace(&[
		"-c",
		&format!("cd one; {look}; cd ../two; {look}; cd ../one; {look}"),
	]);
	for (name, expected) in [("one/input", Access::Stat), ("two/input", Access::Absent)] {
		let access = trace.access_map.get(&project.path(name));
		assert_eq!(access, Some(&expected), "{name}");
	}
}
