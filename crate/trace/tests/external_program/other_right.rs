use std::ffi::OsString;

use trace::{Access, Changed};

use crate::program::program_on_path;
use crate::project::Project;
use crate::rare_way::project as rare_way;

const OWN_NAMESPACE: &str = "unshare -Ur true";
const TAKE_AWAY: &str =
	"echo good >locked; chmod 000 locked; echo good >readonly; chmod 444 readonly";

fn project() -> Option<Project> {
	let project = Project::with_supervisor();
	assert!(project.passes(TAKE_AWAY));
	project.passes(OWN_NAMESPACE).then_some(project)
}

#[test]
fn file_read_with_more_rights_than_ours_is_read() {
	if let Some(project) = project() {
		let trace = project.trace(&["-c", "unshare -Ur grep -q good locked"]);
		let access = trace.access_map.get(&project.path("locked"));
		assert_eq!(access, Some(&Access::Read));
		let is_open = project.passes("cat locked");
		assert_eq!(project.try_recorded(&trace).is_ok(), is_open);
	}
}

#[test]
fn file_written_with_more_rights_than_ours_is_written() {
	for script in [
		"echo evil >readonly",
		"echo evil >>readonly",
		"truncate -s 1 readonly",
	] {
		if let Some(project) = project() {
			let trace = project.trace(&["-c", &format!("unshare -Ur bash -c '{script}'")]);
			let path = project.path("readonly");
			assert!(trace.written_set.contains(&path), "{script}");
		}
	}
}

#[test]
fn file_in_a_folder_closed_to_us_is_told() {
	if let Some(project) = project() {
		project.write("closed/input", "good\n");
		assert!(project.passes("chmod 000 closed"));
		let is_open = project.passes("cat closed/input");
		let trace = project.trace(&["-c", "unshare -Ur cat closed/input"]);
		assert!(is_open || !trace.unseen_list.is_empty());
		assert!(project.passes("chmod 700 closed"));
	}
}

#[test]
fn file_in_a_closed_folder_opened_below_an_own_root_is_told() {
	let (project, program) = rare_way();
	if !project.passes(OWN_NAMESPACE) {
		return;
	}
	project.write("closed/input", "good\n");
	assert!(project.passes("chmod 000 closed"));
	let is_open = project.passes("cat closed/input");
	let script = format!(
		"unshare -Ur {program} 'in root' closed/input",
		program = program.display()
	);
	let trace = project.trace(&["-c", &script]);
	assert!(is_open || !trace.unseen_list.is_empty());
	assert!(project.passes("chmod 700 closed"));
}

#[test]
fn file_below_a_folder_that_closed_behind_the_command_is_told() {
	let project = Project::with_supervisor();
	project.write("outer/inner/input", "good\n");
	let trace = project.trace(&[
		"-c",
		"cd outer/inner; chmod 000 ../../outer; cat input; status=$?; chmod 700 \"$OLDPWD/outer\"; exit $status",
	]);
	let access = trace.access_map.get(&project.path("outer/inner/input"));
	assert!(!trace.unseen_list.is_empty() || access == Some(&Access::Read));
}

#[test]
fn refused_open_of_our_own_rights_is_only_a_look() {
	let project = Project::with_supervisor();
	assert!(project.passes(TAKE_AWAY));
	if !project.passes("cat locked") {
		let trace = project.trace(&["-c", "! cat locked; ! echo a >>readonly"]);
		assert_eq!(trace.unseen_list, []);
		for name in ["locked", "readonly"] {
			let path = project.path(name);
			assert_eq!(trace.access_map.get(&path), Some(&Access::Stat));
			assert!(!trace.written_set.contains(&path));
		}
	}
}

#[test]
fn command_that_had_given_up_its_rights_before_loses_nothing() {
	let project = Project::with_supervisor();
	let script = "mount -t tmpfs none home && exec true";
	let namespace = ["-Urm", "bash", "-c", script];
	if project.passes("unshare -Urm true") {
		let program = program_on_path("unshare");
		for (outer_list, expected) in [
			(vec![], vec![Changed::AnyPrivilege]),
			(
				["setpriv", "--no-new-privs"].map(OsString::from).to_vec(),
				vec![],
			),
		] {
			let captured = project.watched_under(&outer_list, &program, &namespace);
			assert!(captured.passed(), "{captured:?}");
			assert_eq!(project.report().changed_list, expected);
		}
	}
}
