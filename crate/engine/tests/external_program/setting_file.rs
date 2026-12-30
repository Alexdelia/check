use std::fs;

use insta::assert_snapshot;

use crate::hook_project::hook;
use crate::project::{Project, engine_program};

const MOVED: &str = "dx/check.toml";
const RED: &str = "[check.a]\ncommand = [\"tool\"]\ninput = [\"**\"]\nparser = \"gcc\"\n";

fn moved_project() -> Project {
	let project = Project::new(RED);
	project.tool("tool", "echo 'a.txt:1:1: error: one'; exit 1");
	project.write("a.txt", "a\n");
	project.write(MOVED, RED);
	fs::remove_file(project.root().join("check.toml")).unwrap();
	project.commit("moved");
	project
}

#[test]
fn report_names_the_file_and_the_hints_repeat_it() {
	let mut project = moved_project();
	let typed = ["run", "--config", MOVED];

	assert_eq!(project.code(&[typed.as_slice(), &["full"]].concat()), 1_i32);
	assert_snapshot!(
		"typed",
		project.shown(&[typed.as_slice(), &["full"]].concat())
	);
	let document = project.document(&[typed.as_slice(), &["full", "json"]].concat());
	assert_eq!(document["config"], MOVED);

	project.set("CHECK_CONFIG", MOVED);
	let shown = project.shown(&["run", "full"]);
	assert!(!shown.contains("--config"), "{shown}");
	assert_eq!(project.document(&["run", "full", "json"])["config"], MOVED);
}

#[test]
fn pinned_check_is_given_the_path_a_variable_named() {
	let mut project = moved_project();
	project.set("CHECK_SHELL", "inherit");
	project.set("CHECK_CONFIG", MOVED);
	project.tool("check", "printf '%s\\n' \"$@\" >\"$top/pinned.log\"");
	let path = project.root().join(MOVED);

	assert_eq!(project.code(&["run", "full", "--", "force"]), 0_i32);

	assert_eq!(
		fs::read_to_string(project.path("pinned.log")).unwrap(),
		format!(
			"run\nfull\n--config\n{path}\n--\nforce\n",
			path = path.display()
		)
	);
}

#[test]
fn check_that_is_turned_off_is_counted_and_told() {
	let project = Project::new(
		"[check.a]\ncommand = [\"true\"]\ninput = [\"**\"]\n\n[check.b]\ncommand = [\"true\"]\nenable = false\n",
	);

	assert_snapshot!("disabled", project.shown(&["run", "full"]));
	assert_snapshot!("disabled_plan", project.shown(&["run", "full", "plan"]));
	let document = project.document(&["run", "full", "json"]);
	assert_eq!(document["check"][1]["name"], "b");
	assert_eq!(document["check"][1]["status"], "skipped");
	assert_eq!(document["check"][1]["reason"], "disabled");
	let asked = project.document(&["run", "full", "json", "--name", "a"]);
	assert_eq!(asked["check"].as_array().unwrap().len(), 1);
}

#[test]
fn setting_without_a_check_passes_by_hand_and_never_in_a_hook() {
	for (label, setting) in [
		("no_check", "[hook]\nfix = false\n"),
		(
			"every_check_off",
			"[check.a]\ncommand = [\"true\"]\nenable = false\n",
		),
	] {
		let project = Project::new(setting);
		hook(
			&project,
			"pre-commit",
			&format!(
				"exec {program} hook pre-commit",
				program = engine_program().display()
			),
		);

		assert_snapshot!(
			format!("{label}_in_a_hook"),
			project.shown(&["hook", "pre-commit"])
		);
		assert_snapshot!(label, project.shown(&["run"]));
		let warning = project.document(&["run", "json"])["warning"].to_string();
		assert!(warning.contains("no check to run"), "{warning}");
	}
}
