use assert_cmd::Command;
use serde_json::Value;

use crate::project::{Project, ended};

const INTERRUPTED: &str =
	"mkfifo \"$1\"; check --full --json & read -r line <\"$1\"; kill -INT $!; wait $!";
const KEY_LIST: [&str; 11] = [
	"base",
	"check",
	"duration_ms",
	"error",
	"fixed",
	"passed",
	"run_dir",
	"target",
	"touched",
	"version",
	"warning",
];

fn key_list(document: &Value) -> Vec<&str> {
	let mut found: Vec<&str> = document
		.as_object()
		.expect("not an object")
		.keys()
		.map(String::as_str)
		.collect();
	found.sort_unstable();
	found
}

#[test]
fn every_exit_prints_1_document() {
	let project = Project::sample();
	project.write("data.txt", "forbidden\n");
	for (argument_list, code) in [
		(["--json"].as_slice(), 1_i32),
		(&["--json", "final-newline"], 0_i32),
		(&["--json", "wrod"], 64_i32),
		(&["--json", "--forse"], 64_i32),
		(&["--json", "--full", "--base=main"], 64_i32),
		(&["--fix", "--staged", "--json"], 64_i32),
		(&["--color=always", "--json", "wrod"], 64_i32),
		(&["--json", "--commit", "nowhere"], 64_i32),
		(&["--json", "--file", "/"], 64_i32),
	] {
		let ended = project.check(argument_list);
		assert_eq!(ended.code, Some(code), "{argument_list:?}: {ended:?}");
		let document = ended.document();
		assert_eq!(key_list(&document), KEY_LIST, "{argument_list:?}");
		assert_eq!(document["passed"], code == 0_i32, "{argument_list:?}");
		assert_eq!(
			document["error"].is_null(),
			code < 64_i32,
			"{argument_list:?}"
		);
	}
}

#[test]
fn a_bad_setting_file_is_a_document_too() {
	for (setting, code) in [("preset = [", 78_i32), ("preset = [\"nope\"]", 78_i32)] {
		let project = Project::new(&[("check.toml", setting)]);
		let ended = project.check(&["--json"]);
		assert_eq!(ended.code, Some(code), "{ended:?}");
		assert_eq!(ended.document()["error"]["path"], "check.toml", "{ended:?}");
	}
	let missing = Project::new(&[("a.txt", "x\n")]).check(&["--json"]);
	assert_eq!(missing.code, Some(78_i32));
	assert_eq!(key_list(&missing.document()), KEY_LIST);
}

#[test]
fn a_plan_and_a_list_are_documents() {
	let project = Project::sample();
	assert_eq!(
		key_list(&project.check(&["--plan", "--json"]).document()),
		KEY_LIST
	);
	let list = project.check(&["list", "--json"]).document();
	assert_eq!(list["check"][0]["name"], "merge-conflict");
	assert_eq!(
		project.check(&["list", "--json", "--forse"]).code,
		Some(64_i32)
	);
}

#[test]
fn no_cache_folder_is_a_document() {
	let project = Project::sample();
	let ended = ended(
		project
			.command(&project.root())
			.arg("--json")
			.env_remove("HOME")
			.env_remove("CHECK_CACHE_DIR"),
	);
	assert_ne!(ended.code, Some(0_i32));
	assert_eq!(key_list(&ended.document()), KEY_LIST);
}

#[test]
fn a_missing_program_is_a_document() {
	let project = Project::new(&[(
		"check.toml",
		"[check.gone]\ncommand = [\"no-such-program\"]\ninput = [\"check.toml\"]\n",
	)]);
	let ended = project.check(&["--full", "--json"]);
	assert_eq!(ended.code, Some(69_i32), "{ended:?}");
	assert_eq!(key_list(&ended.document()), KEY_LIST);
}

#[test]
fn an_interrupted_run_is_a_document() {
	let project = Project::bare(&[]);
	let up = project.outside("up");
	project.write(
		"check.toml",
		&format!(
			"[check.wait]\ncommand = [\"bash\", \"-c\", \"echo up >{up}; read -r line <{up}\"]\ninput = [\"check.toml\"]\n",
			up = up.display()
		),
	);
	let ended = ended(
		project
			.sandboxed(Command::new("bash"), &project.root())
			.args(["-c", INTERRUPTED, "interrupted"])
			.arg(&up),
	);
	assert_eq!(ended.code, Some(130_i32), "{ended:?}");
	let document = ended.document();
	assert_eq!(key_list(&document), KEY_LIST);
	assert_eq!(document["error"]["message"], "interrupted");
}
