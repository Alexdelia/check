use std::fs::{self, File};
use std::time::SystemTime;

use insta::assert_snapshot;

use crate::project::Project;

const GOOD: &str = "#[must_use]\npub const fn double(value: u32) -> u32 {\n\tvalue * 2\n}\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n";
const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const TEST: &str = "#[test]\nfn doubles() {\n\tassert_eq!(sample::double(2), 4);\n}\n";
const UNUSED: &str = "pub fn double(value: u32) -> u32 {\n\tlet unused = 1;\n\tvalue * 2\n}\n";
const WRONG: &str = "#[must_use]\npub const fn double(value: u32) -> u32 {\n\tvalue * 3\n}\n";

pub(crate) fn cargo_project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.write("Cargo.toml", MANIFEST);
	project.write("Cargo.lock", LOCK);
	project.write(".gitignore", "target\n");
	project.write("src/lib.rs", GOOD);
	project.write("tests/sample.rs", TEST);
	project.commit("sample");
	project
}

fn modified(project: &Project, name: &str) -> SystemTime {
	fs::metadata(project.root().join(name))
		.unwrap()
		.modified()
		.unwrap()
}

fn write_as_of(project: &Project, name: &str, text: &str, time: SystemTime) {
	project.write(name, text);
	File::options()
		.write(true)
		.open(project.root().join(name))
		.unwrap()
		.set_modified(time)
		.unwrap();
}

#[test]
fn clippy_uses_its_own_target_dir_and_answers_from_the_store() {
	let project = cargo_project("preset = [\"clippy\"]\n");
	assert_snapshot!("clippy_green", project.shown(&["run", "full"]));
	assert!(project.root().join("target/check/lint").is_dir());
	project.write("src/lib.rs", UNUSED);
	assert_snapshot!("clippy_red", project.shown(&["run", "full"]));
	project.write("src/lib.rs", GOOD);
	assert_snapshot!("clippy_stored", project.shown(&["run", "full"]));
}

#[test]
fn content_that_changed_under_an_old_date_is_still_judged() {
	let project = cargo_project("preset = [\"clippy\"]\n");
	let time = modified(&project, "src/lib.rs");
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	write_as_of(&project, "src/lib.rs", UNUSED, time);

	assert_eq!(project.code(&["run", "full"]), 1_i32);
}

#[test]
fn failed_test_is_shown_and_old_content_is_never_passed() {
	let project = cargo_project("preset = [\"test\"]\n");
	let time = modified(&project, "src/lib.rs");
	assert_snapshot!("test_green", project.shown(&["run", "full"]));
	write_as_of(&project, "src/lib.rs", WRONG, time);

	assert_snapshot!("test_red", project.shown(&["run", "full"]));
	write_as_of(&project, "src/lib.rs", GOOD, time);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
}

#[test]
fn staged_content_is_built_and_not_the_worktree() {
	let project = cargo_project("preset = [\"clippy\"]\n");
	project.write("src/lib.rs", UNUSED);
	project.git(&["add", "--all"]);
	project.write("src/lib.rs", GOOD);

	assert_eq!(project.code(&["run", "full", "staged"]), 1_i32);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
}

#[test]
fn build_script_that_is_repaired_outside_of_the_repository_is_judged_again() {
	for preset in ["clippy", "test"] {
		let project = cargo_project(&format!("preset = [\"{preset}\"]\n"));
		project.write(
			"build.rs",
			"fn main() {\n\tassert!(std::fs::exists(\"../tool\").unwrap(), \"no tool\");\n}\n",
		);
		let shown = project.shown(&["run", "full"]);
		assert!(
			shown.contains("failed to run custom build command"),
			"{shown}"
		);
		assert_eq!(project.code(&["run", "full"]), 1_i32);
		fs::write(project.path("tool"), "").unwrap();

		assert_eq!(project.code(&["run", "full"]), 0_i32, "{preset}");
	}
}
