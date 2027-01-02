use std::fs;

use capture::Captured;

use crate::gate::{FULL, HOOK, LOG, WHOLE, gated_project, when_changed};
use crate::project::Project;

const EACH: &str = "[check.a]\ncommand = [\"gated\", \"{file}\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n";
const FORCE_IN_TURN: [&str; 5] = ["run", "full", "force", "--jobs", "1"];
const INSTALL: &str = "[check.a]\ncommand = [\"pip\", \"install\", \"-e\", \".\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\nstage = \"commit\"\n";
const IN_TURN: [&str; 4] = ["run", "full", "--jobs", "1"];
pub(crate) const NOT_COMPARED: &str = "packages of .venv changed during the run: result not stored";
pub(crate) const RECORD: &str = ".venv/lib/python3.13/site-packages/six-1.dist-info/RECORD";
const STAGED_IN_TURN: [&str; 5] = ["run", "full", "staged", "--jobs", "1"];

fn python_project(setting: &str, body: &str) -> Project {
	let project = gated_project(setting, body);
	project.write(".gitignore", ".venv\n");
	project.write(".venv/pyvenv.cfg", "");
	project.write(".venv/bin/python", "");
	project.write(RECORD, "1\n");
	project.write("b.txt", "b\n");
	project.commit("environment");
	project
}

fn moved_once(project: &Project, argument_list: &[&str]) -> Captured {
	when_changed(project, argument_list, 1, &|_| {
		project.write("a.txt", "moved\n");
	})
}

#[test]
fn packages_that_change_in_the_second_run_leave_nothing_stored() {
	let project = python_project(WHOLE, "");
	let captured = when_changed(&project, &FULL, 2, &|turn| {
		if turn == 0 {
			project.write("a.txt", "moved\n");
		} else {
			project.write(RECORD, "2\n");
		}
	});
	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert!(
		project.masked(&captured).contains(NOT_COMPARED),
		"{captured:?}"
	);

	project.write(RECORD, "1\n");
	let known = project.line_count(LOG);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), known.saturating_add(1));
}

#[test]
fn pass_beside_packages_that_cannot_be_compared_is_not_stored_after_the_second_run() {
	let project = python_project(WHOLE, "");
	fs::remove_dir_all(project.root().join(".venv")).unwrap();
	project.write("poetry.lock", "");
	project.tool("poetry", "exit 0");
	project.commit("poetry");
	let captured = moved_once(&project, &FULL);
	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	let known = project.line_count(LOG);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), known.saturating_add(1));
}

#[test]
fn install_is_refused_when_the_second_run_goes_to_a_copy() {
	let project = python_project(INSTALL, "");
	project.tool("pip", "exec gated \"$@\"");
	project.write("a.txt", "staged\n");
	project.git(&["add", "a.txt"]);
	let captured = moved_once(&project, &HOOK);
	let shown = project.masked(&captured);

	assert_eq!(captured.code, Some(1_i32), "{shown}");
	assert!(
		shown.contains("not judged: it installs the copy of the commit into .venv of the worktree"),
		"{shown}"
	);
	assert_eq!(project.line_count(LOG), 1, "{shown}");
}

#[test]
fn environment_that_the_second_run_changes_from_its_copy_is_told() {
	let project = python_project(
		WHOLE,
		&format!("if [ ! -e .venv ]; then echo 2 >\"$top/work/{RECORD}\"; fi"),
	);
	project.write("a.txt", "staged\n");
	project.git(&["add", "a.txt"]);
	let captured = moved_once(&project, &HOOK);
	let shown = project.masked(&captured);

	assert_eq!(captured.code, Some(1_i32), "{shown}");
	assert!(
		shown.contains("changed .venv from the copy of the commit"),
		"{shown}"
	);
	assert_eq!(project.line_count(LOG), 2, "{shown}");
}

#[test]
fn packages_changed_before_the_second_run_are_not_its_fault() {
	let project = python_project(WHOLE, "");
	project.write("a.txt", "staged\n");
	project.git(&["add", "a.txt"]);
	let captured = when_changed(&project, &HOOK, 1, &|_| {
		project.write("a.txt", "moved\n");
		project.write(RECORD, "2\n");
	});
	let shown = project.masked(&captured);

	assert_eq!(captured.code, Some(0_i32), "{shown}");
	assert!(shown.contains(NOT_COMPARED), "{shown}");
	assert_eq!(project.line_count(LOG), 2, "{shown}");
}

#[test]
fn file_judged_with_other_packages_is_not_stored_when_it_ends() {
	let project = python_project(EACH, "if [ \"$1\" = b.txt ]; then sleep 0.1; fi");
	let captured = when_changed(&project, &IN_TURN, 1, &|_| {
		project.write(RECORD, "2\n");
	});
	assert!(
		project.masked(&captured).contains(NOT_COMPARED),
		"{captured:?}"
	);

	project.write(RECORD, "1\n");
	let known = project.line_count(LOG);
	assert_eq!(project.code(&IN_TURN), 0_i32);
	assert_eq!(project.line_count(LOG), known.saturating_add(2));
}

#[test]
fn file_judged_with_other_imported_code_is_not_stored_when_it_ends() {
	let project = python_project(EACH, "if [ \"$1\" = b.txt ]; then sleep 0.1; fi");
	let source = project.root().join("src");
	project.write(
		".venv/lib/python3.13/site-packages/own.pth",
		source.to_str().unwrap(),
	);
	project.write("src/app.py", "value = 1\n");
	project.commit("source");
	project.write("notes.md", "saved\n");
	let captured = when_changed(&project, &STAGED_IN_TURN, 1, &|_| {
		project.write("src/app.py", "value = 2\n");
	});
	let shown = project.masked(&captured);
	assert_eq!(captured.code, Some(1_i32), "{shown}");
	assert!(shown.contains("imports src of the worktree"), "{shown}");

	project.write("src/app.py", "value = 1\n");
	let known = project.line_count(LOG);
	assert_eq!(project.code(&STAGED_IN_TURN), 0_i32);
	assert_eq!(project.line_count(LOG), known.saturating_add(2));
}

#[test]
fn failure_with_other_packages_is_never_answered_by_an_older_pass() {
	let project = python_project(
		EACH,
		&format!(
			"if [ \"$1\" = b.txt ] && [ \"$(<{RECORD})\" = 2 ]; then echo \"$1:1:1: error: other package\"; exit 1; fi"
		),
	);
	assert_eq!(project.code(&IN_TURN), 0_i32);
	let captured = when_changed(&project, &FORCE_IN_TURN, 2, &|turn| {
		if turn == 0 {
			project.write("a.txt", "moved\n");
			project.write(RECORD, "2\n");
		}
	});

	assert_eq!(captured.code, Some(1_i32), "{captured:?}");
}
