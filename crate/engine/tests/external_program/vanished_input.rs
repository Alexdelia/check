use std::fs;

use crate::gate::{FULL, WHOLE, gated_project, when_changed};
use crate::project::Project;

const EACH: &str =
	"[check.a]\ncommand = [\"gated\", \"{file}\"]\nfile = [\"*.txt\"]\ninput = [\"rule.cfg\"]\n";
const EVERY_FILE: &str =
	"[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n";
const NEEDS_RULE: &str = "test -e rule.cfg";
const NEEDS_TEXT: &str = "test -e need.txt";

fn for_a_moment<'project>(project: &'project Project, name: &'project str) -> impl Fn(usize) {
	move |_| {
		project.write(name, "x\n");
		fs::write(project.path("moment"), "").unwrap();
	}
}

#[test]
fn input_that_is_there_only_during_the_run_gives_no_pass() {
	for (setting, name, needs) in [
		(WHOLE, "need.txt", NEEDS_TEXT),
		(EVERY_FILE, "need.txt", NEEDS_TEXT),
		(EACH, "rule.cfg", NEEDS_RULE),
	] {
		let body = format!(
			"{needs} || exit 1\nif [ -e \"$top/moment\" ]; then rm {name} \"$top/moment\"; fi"
		);
		let project = gated_project(setting, &body);
		let captured = when_changed(&project, &FULL, 1, &for_a_moment(&project, name));

		assert_eq!(captured.code, Some(1_i32), "{setting} {captured:?}");
		assert_eq!(project.code(&FULL), 1_i32, "{setting}");
	}
}

#[test]
fn branch_that_is_switched_and_switched_back_gives_no_pass() {
	for own in ["", "\necho x >draft; rm draft"] {
		switched_and_back(own);
	}
}

fn switched_and_back(own: &str) {
	let project = gated_project(
		WHOLE,
		&format!(
			"{NEEDS_TEXT} || exit 1\nif [ -e \"$top/moment\" ]; then rm \"$top/moment\"; git checkout --quiet topic; fi{own}"
		),
	);
	project.git(&["checkout", "--quiet", "-b", "other"]);
	project.write("need.txt", "x\n");
	project.write("notes.md", "other\n");
	project.commit("other");
	project.git(&["checkout", "--quiet", "topic"]);
	project.write("need.txt", "x\n");
	assert_eq!(project.code(&FULL), 0_i32);
	fs::remove_file(project.root().join("need.txt")).unwrap();
	let captured = when_changed(&project, &FULL, 1, &|_| {
		project.git(&["checkout", "--quiet", "other"]);
		fs::write(project.path("moment"), "").unwrap();
	});

	assert_eq!(captured.code, Some(1_i32), "{captured:?}");
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn check_that_makes_and_removes_a_file_costs_1_more_run_and_then_nothing() {
	let project = gated_project(WHOLE, "echo x >draft.txt; rm draft.txt");

	assert_eq!(project.shown(&FULL), "OK 1|0/1 TIME\nexit Some(0)\n");
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
	project.write("a.txt", "b\n");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 3);
}

#[test]
fn file_that_is_saved_by_a_new_one_beside_the_inputs_costs_no_run() {
	let project = gated_project(
		"[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n",
		"",
	);
	project.write(".gitignore", "note\n");
	project.commit("ignore");
	let captured = when_changed(&project, &FULL, 1, &|_| {
		project.write("note.draft", "x\n");
		fs::rename(
			project.root().join("note.draft"),
			project.root().join("note"),
		)
		.unwrap();
	});

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(project.line_count("gated.log"), 1);
}

#[test]
fn folder_that_can_hold_no_input_is_not_watched() {
	let project = gated_project(
		"[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"part/*.txt\"]\n",
		"echo x >draft; rm draft",
	);
	project.write("part/a.txt", "a\n");
	project.commit("part");

	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 1);
}
