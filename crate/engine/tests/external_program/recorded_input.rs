use std::fs;

use capture::Captured;

use crate::gate::{FULL, LOG};
use crate::project::Project;
use crate::started::Started;

const GATED: &str = r#"
read -r word <state
echo "run $word" >>"$top/gated.log"
if GATE; then
	echo go >"$top/started"
	read -r _ <"$top/gate"
fi
[ "$word" != bad ]
"#;
const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\n";

fn changed_while_it_ran(project: &Project, count: usize) -> Captured {
	let run = Started::new(project, "run", &FULL);
	for turn in 0..count {
		drop(fs::read(project.path("started")).unwrap());
		project.write("state", ["bad\n", "one\n", "two\n"][turn]);
		fs::write(project.path("gate"), "go\n").unwrap();
	}
	run.end()
}

fn project(body: &str) -> Project {
	let project = Project::new(SETTING);
	project.tool("tool", body);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project.write(".gitignore", "state\n");
	project.write("a.txt", "a\n");
	project.write("state", "good\n");
	project.commit("files");
	project
}

#[test]
fn ignored_input_that_moved_during_the_run_is_judged_again() {
	let first_only = "mkdir \"$top/first\" 2>/dev/null";
	let project = project(&GATED.replace("GATE", first_only));
	let moved = changed_while_it_ran(&project, 1);

	assert_eq!(
		moved.code,
		Some(1_i32),
		"{shown} {log}",
		log = fs::read_to_string(project.path(LOG)).unwrap(),
		shown = project.masked(&moved)
	);
	assert_eq!(project.line_count(LOG), 2);
	project.write("state", "good\n");
	assert_eq!(project.shown(&FULL), "OK 1|0/1 TIME\nexit Some(0)\n");
	assert_eq!(project.line_count(LOG), 3);
	project.write("a.txt", "other\n");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), 3);
}

#[test]
fn ignored_input_that_moves_in_each_run_has_no_verdict() {
	let project = project(&GATED.replace("GATE", "true"));
	let moved = changed_while_it_ran(&project, 3);

	let shown = project.masked(&moved);
	assert!(
		shown.contains("state keeps changing: judged 3 times, no verdict"),
		"{shown}"
	);
	assert!(shown.contains("input = [\"!state\"]"), "{shown}");
	assert_eq!(moved.code, Some(1_i32), "{shown}");
	assert_eq!(project.line_count(LOG), 3);
}

#[test]
fn run_that_changed_what_it_had_read_is_never_stored() {
	let project = project("read -r word <state; echo used >state; [ \"$word\" = good ]");
	let shown = project.shown(&FULL);

	assert!(
		shown.contains(
			"warning: a: changed state after it read it: result not stored\nhelp: if it does not matter: input = [\"!state\"]\n"
		),
		"{shown}"
	);
	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn command_that_asks_git_runs_again_after_each_edit_and_commit() {
	let project = project("echo run >>\"$top/gated.log\"; git status --porcelain");
	for expected in [1, 1] {
		let captured = project.check(&FULL);
		assert_eq!(
			captured.code,
			Some(0_i32),
			"{text}",
			text = captured.error_text()
		);
		assert_eq!(
			project.line_count(LOG),
			expected,
			"{shown}",
			shown = project.masked(&captured)
		);
	}
	project.write("a.txt", "other\n");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), 2);
	project.commit("other");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), 3);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), 3);
}

#[test]
fn command_that_only_asks_where_the_repository_is_holds_after_a_commit() {
	let project = project("echo run >>\"$top/gated.log\"; [ -e .git ]");
	assert_eq!(project.code(&FULL), 0_i32);
	project.write("a.txt", "other\n");
	project.commit("other");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), 1);
}
