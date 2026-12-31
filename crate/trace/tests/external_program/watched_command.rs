use trace::{Access, Changed, Unseen, probe};

use crate::project::Project;

#[test]
fn use_of_a_script_is_seen() {
	assert_eq!(probe(), Ok(()));
	let project = Project::with_supervisor();
	project.write("input", "good\n");
	let captured = project.watched(&[
		"-c",
		"read -r line <input; [ -e gone ]; echo $line >made; (exit 3)",
	]);
	assert_eq!(captured.code, Some(3_i32), "{captured:?}");
	let report = project.report();
	assert_eq!(report.changed_list, Vec::<Changed>::new());
	assert!(report.not_started.is_none());
	let trace = report.trace.map(|()| project.watched_trace()).unwrap();
	assert_eq!(trace.unseen_list, Vec::<Unseen>::new());
	for (name, access) in [("input", Access::Read), ("gone", Access::Absent)] {
		assert_eq!(trace.access_map.get(&project.path(name)), Some(&access));
	}
	assert!(trace.written_set.contains(&project.path("made")));
}

#[test]
fn own_door_leads_to_the_file_behind_it() {
	let project = Project::with_supervisor();
	project.write("input", "good\n");
	for (script, access) in [
		("test -e /proc/self/cwd/input", Access::Stat),
		(
			"bash -c 'read -r line </proc/$PPID/cwd/input; :'; :",
			Access::Read,
		),
		("exec 3<input; read -r line </proc/self/fd/3", Access::Read),
		("exec 3<input; read -r line </dev/fd/3", Access::Read),
	] {
		assert!(project.watched(&["-c", script]).passed(), "{script}");
		let trace = project.read_trace().unwrap();
		assert_eq!(trace.unseen_list, Vec::<Unseen>::new(), "{script}");
		let found = trace.access_map.get(&project.path("input"));
		assert_eq!(found, Some(&access), "{script}");
	}
}
