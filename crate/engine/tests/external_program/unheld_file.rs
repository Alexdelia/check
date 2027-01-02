use std::fs;

use crate::project::Project;

const COMMIT: [&str; 4] = ["run", "full", "--commit", "HEAD"];
const FULL: [&str; 2] = ["run", "full"];
const LOG: &str = "tool.log";
const OWN: &str = "[check.a]\ncommand = [\"tool\"]\n";
const STAGED: [&str; 3] = ["run", "full", "staged"];
const WARNING: &str = "lib/x.py is ignored by git, the commit does not hold it";

fn project_of(setting: &str, body: &str) -> Project {
	let project = Project::new(setting);
	project.tool("tool", &format!("echo run >>\"$top/{LOG}\"; {body}"));
	project.write(".gitignore", "lib/\nCargo.lock\n");
	project.write("a.txt", "one\n");
	project.commit("first");
	project.write("lib/x.py", "1\n");
	project
}

#[track_caller]
fn assert_ends(project: &Project, argument_list: &[&str], code: i32, count: usize) -> String {
	let known = project.line_count(LOG);
	let shown = project.shown(argument_list);
	assert!(shown.ends_with(&format!("exit Some({code})\n")), "{shown}");
	assert_eq!(
		project.line_count(LOG),
		known.saturating_add(count),
		"{shown}"
	);
	shown
}

#[test]
fn ignored_file_a_red_first_run_asked_for_is_copied_and_told() {
	for body in [
		"read -r _ <lib/x.py",
		"for f in *; do [ \"$f\" = lib ] && exit 0; done; exit 1",
	] {
		let project = project_of(OWN, body);
		project.write("b.txt", "edit\n");
		let first = assert_ends(&project, &STAGED, 0, 2);
		let again = assert_ends(&project, &STAGED, 0, 0);
		if body.starts_with("read") {
			for shown in [first, again] {
				assert_eq!(shown.matches(WARNING).count(), 1, "{shown}");
				assert!(
					shown.contains("made on each machine: [check.a] input = [\"lib/x.py\"]"),
					"{shown}"
				);
			}
		}
	}
}

#[test]
fn ignored_file_a_run_by_hand_used_is_in_the_copy_at_once() {
	let project = project_of(
		OWN,
		"read -r _ <lib/x.py && read -r word <a.txt && [ -n \"$word\" ]",
	);
	assert!(!assert_ends(&project, &FULL, 0, 1).contains("ignored by git"));
	project.write("a.txt", "two\n");
	project.git(&["add", "a.txt"]);
	project.write("a.txt", "three\n");
	let shown = assert_ends(&project, &STAGED, 0, 1);
	assert_eq!(shown.matches(WARNING).count(), 1, "{shown}");
}

#[test]
fn file_that_is_only_new_is_missing_in_the_copy() {
	let project = project_of(OWN, "read -r _ <new.py");
	project.write("new.py", "1\n");
	let shown = assert_ends(&project, &STAGED, 1, 1);
	assert!(!shown.contains("ignored by git"), "{shown}");
}

#[test]
fn named_input_and_lock_file_are_used_without_a_warning() {
	let named = project_of(
		"[check.a]\ncommand = [\"tool\"]\ninput = [\"lib/x.py\", \"a.txt\"]\n",
		"read -r _ <lib/x.py",
	);
	named.write("b.txt", "edit\n");
	let named_end = assert_ends(&named, &STAGED, 0, 1);
	assert!(!named_end.contains("ignored by git"), "{named_end}");

	let locked = project_of(OWN, "read -r _ <Cargo.lock");
	locked.write("Cargo.lock", "1\n");
	locked.write("b.txt", "edit\n");
	let shown = assert_ends(&locked, &STAGED, 0, 2);
	assert!(!shown.contains("ignored by git"), "{shown}");
}

#[test]
fn failure_with_the_ignored_file_counts_and_is_not_run_a_third_time() {
	let project = project_of(OWN, "read -r _ <lib/x.py; exit 1");
	project.write("b.txt", "edit\n");
	let shown = assert_ends(&project, &COMMIT, 1, 2);
	assert!(shown.contains(WARNING), "{shown}");
	fs::remove_dir_all(project.root().join("lib")).unwrap();
	drop(assert_ends(&project, &COMMIT, 1, 1));
}

#[test]
fn commit_of_a_part_after_a_run_by_hand_runs_nothing() {
	let project = project_of(OWN, "read -r _ <a.txt; [ -d src ]");
	project.write(".venv/pyvenv.cfg", "");
	project.write(".venv/bin/python", "");
	let source = project.root().join("src");
	project.write(
		".venv/lib/python3.13/site-packages/own.pth",
		source.to_str().unwrap(),
	);
	project.write(".gitignore", "lib/\n.venv/\n");
	project.write("src/app.py", "1\n");
	project.write("a.txt", "two\n");
	project.write("later.txt", "later\n");
	drop(assert_ends(&project, &FULL, 0, 1));
	project.git(&["add", "a.txt", "src", ".gitignore"]);
	drop(assert_ends(&project, &STAGED, 0, 0));
	project.write("a.txt", "three\n");
	drop(assert_ends(&project, &STAGED, 0, 0));
	project.git(&["add", "a.txt"]);
	drop(assert_ends(&project, &STAGED, 0, 1));
}
