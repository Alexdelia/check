use std::env;
use std::fs;
use std::os::unix::fs::symlink;

use crate::project::Project;

const BUILD: &str = "fn main() {\n\tprintln!(\"cargo::rerun-if-changed=build.rs\");\n\tassert!(std::process::Command::new(\"word\").status().unwrap().success());\n}\n";
const FULL: [&str; 2] = ["run", "full"];
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n";
const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const SILENT: &str = "fn main() {\n\tprintln!(\"cargo::rerun-if-changed=build.rs\");\n\tassert_eq!(std::fs::read_to_string(\"data.txt\").unwrap(), \"good\");\n}\n";

fn cargo_project(preset: &str, source: &str) -> Project {
	let project = Project::new(&format!("preset = [\"{preset}\"]\n"));
	project.write("Cargo.toml", MANIFEST);
	project.write("Cargo.lock", LOCK);
	project.write(".gitignore", "target\nmade.*\n");
	project.write("src/lib.rs", source);
	project
}

fn passed_text(project: &Project, argument_list: &[&str]) -> String {
	let captured = project.check(argument_list);
	let text = project.masked(&captured);
	assert_eq!(captured.code, Some(0_i32), "{text}");
	text
}

#[test]
fn build_that_reads_an_ignored_file_is_stored_until_that_file_changes() {
	for (preset, source, file) in [
		("clippy", "include!(\"../made.rs\");\n", "made.rs"),
		("rustdoc", "include!(\"../made.rs\");\n", "made.rs"),
	] {
		let project = cargo_project(preset, source);
		project.write(file, "");
		project.commit("sample");
		assert!(!passed_text(&project, &FULL).contains("not stored"));
		let again = passed_text(&project, &FULL);
		assert!(again.contains("CACHE 1"), "{preset} {again}");
		project.write(file, "pub fn broken( {}");
		assert_eq!(project.code(&FULL), 1_i32, "{preset}");
	}
}

#[test]
fn build_that_reads_a_file_outside_of_the_repository_is_stored_until_that_file_changes() {
	let project = cargo_project(
		"clippy",
		"/// Word.\npub const WORD: &str = include_str!(\"../../word.txt\");\n",
	);
	fs::write(project.path("word.txt"), "a").unwrap();
	project.commit("sample");
	assert!(!passed_text(&project, &FULL).contains("not stored"));
	let again = passed_text(&project, &FULL);
	assert!(again.contains("CACHE 1"), "{again}");
	fs::remove_file(project.path("word.txt")).unwrap();
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn documentation_is_built_again_without_the_file_it_included() {
	let project = cargo_project(
		"rustdoc",
		"#![doc = include_str!(\"../GUIDE.md\")]\npub fn word() {}\n",
	);
	project.write("GUIDE.md", "guide\n");
	project.commit("sample");
	assert_eq!(project.code(&FULL), 0_i32);
	fs::remove_file(project.root().join("GUIDE.md")).unwrap();
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn build_script_runs_again_when_the_search_path_changes() {
	for preset in ["clippy", "doctest", "rustdoc", "test"] {
		let mut project = cargo_project(preset, "");
		project.write("build.rs", BUILD);
		project.tool("word", "exit 0");
		project.commit("sample");
		assert_eq!(project.code(&FULL), 0_i32, "{preset}");
		project.set("PATH", env::var_os("PATH").unwrap());
		assert_eq!(project.code(&FULL), 1_i32, "{preset}");
	}
}

#[test]
fn link_to_a_folder_too_large_to_compare_is_judged_each_time() {
	let project = Project::new("[check.a]\ncommand = [\"word\", \"data/\"]\n");
	project.tool("word", "echo run >>\"$top/word.log\"");
	fs::create_dir_all(project.path("data")).unwrap();
	for number in 0_i32..4200_i32 {
		fs::write(project.path(&format!("data/{number}")), "").unwrap();
	}
	symlink("../data", project.root().join("data")).unwrap();
	project.commit("sample");
	for _ in 0_i32..2_i32 {
		let text = passed_text(&project, &FULL);
		assert!(
			text.contains("a: data leads to a folder too large to compare: result not stored"),
			"{text}"
		);
	}
	assert_eq!(project.line_count("word.log"), 2);
}

#[test]
fn history_read_in_a_copy_of_the_files_is_not_stored() {
	let project = Project::new("[check.a]\ncommand = [\"git\", \"--version\"]\n");
	project.write("a.txt", "staged");
	project.git(&["add", "--all"]);
	project.write("a.txt", "worktree");
	let text = passed_text(&project, &["run", "full", "staged"]);
	assert!(text.contains("a: it reads git history"), "{text}");
	assert!(!passed_text(&project, &FULL).contains("not stored"));
}

#[test]
fn submodule_whose_commit_is_not_here_is_named() {
	let project = Project::new("[check.a]\ncommand = [\"true\"]\n");
	project.git(&[
		"update-index",
		"--add",
		"--cacheinfo",
		"160000,0123456789abcdef0123456789abcdef01234567,library",
	]);
	project.git(&["commit", "--quiet", "--message", "library"]);
	let text = passed_text(&project, &["run", "full", "staged"]);
	assert!(
		text.contains("submodule library judged as an empty folder, its commit is not here"),
		"{text}"
	);
}

#[test]
fn file_a_build_script_keeps_silent_about_is_noticed() {
	for preset in ["clippy", "rustdoc", "test"] {
		let project = cargo_project(preset, "");
		project.write("build.rs", SILENT);
		project.write("data.txt", "good");
		project.commit("sample");
		assert_eq!(project.code(&FULL), 0_i32, "{preset}");
		assert_eq!(project.code(&FULL), 0_i32, "{preset}");
		project.write("data.txt", "bad");
		assert_eq!(project.code(&FULL), 1_i32, "{preset}");
		project.write("data.txt", "good");
		assert_eq!(project.code(&FULL), 0_i32, "{preset}");
	}
}
