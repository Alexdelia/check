use insta::assert_snapshot;
use serde_json::Value;

use crate::project::Project;
use crate::word::word_project;

fn failed(project: &Project, argument_list: &[&str], code: i32) -> Value {
	let captured = project.check(argument_list);
	assert_eq!(captured.code, Some(code));
	assert_eq!(captured.error_text(), "");
	let document: Value = serde_json::from_slice(&captured.stdout).unwrap();
	assert_eq!(document["passed"], false);
	document
}

fn masked(project: &Project, mut document: Value) -> Value {
	let folder = document["run_dir"].as_str().unwrap().to_owned();
	assert!(folder.starts_with(project.path("tmp").to_str().unwrap()));
	for pointer in [
		"/base/commit",
		"/duration_ms",
		"/check/0/duration_ms",
		"/run_dir",
	] {
		*document.pointer_mut(pointer).unwrap() = Value::from("MASKED");
	}
	let log = document.pointer_mut("/check/0/log").unwrap();
	*log = log.as_str().unwrap().replace(&folder, "RUN").into();
	document
}

#[test]
fn whole_document_of_a_red_run() {
	let project = word_project();
	project.write("a.txt", "good\nbad\n");
	project.write("b.txt", "good\n");

	let document = masked(&project, failed(&project, &["run", "json"], 1));
	assert_snapshot!("red", serde_json::to_string_pretty(&document).unwrap());
}

#[test]
fn run_without_a_setting_still_writes_a_document() {
	let project = word_project();
	project.git(&["rm", "--quiet", "check.toml"]);

	let document = failed(&project, &["run", "json"], 78);
	assert!(document["error"]["message"].is_string());
}

#[test]
fn wrong_setting_names_its_place_in_the_document() {
	let project = word_project();
	project.write("check.toml", "[check.a]\nwrong = 1\n");

	let document = failed(&project, &["run", "json"], 78);
	assert_eq!(document["error"]["path"], "check.toml");
	assert_eq!(document["error"]["line"], 2_i32);
}

#[test]
fn missing_program_is_broken_in_the_document() {
	let project = Project::new("[check.a]\ncommand = [\"absent-tool\"]\ninput = [\"**\"]\n");

	let document = failed(&project, &["run", "full", "json"], 69);
	assert_eq!(document["check"][0]["status"], "broken");
	assert!(document["error"].is_object());
}

#[test]
fn refused_option_writes_a_document() {
	let document = failed(&word_project(), &["run", "json", "fix", "staged"], 64);
	assert!(document["error"]["help"].is_string());
}
