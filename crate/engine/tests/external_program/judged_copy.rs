use std::fs;
use std::os::unix::fs::symlink;

use tempfile::TempDir;

use crate::project::Project;

const COMMAND: &str = "[check.a]\ncommand = [\"typos\"]\ninput = [\"*.txt\"]\n";
const COMMIT: [&str; 6] = ["run", "full", "--jobs", "1", "--commit", "HEAD"];
const PRESET: &str = "[check.typos]\n";

fn assert_judged_once(project: &Project) {
	for _ in 0..2_u8 {
		let shown = project.shown(&COMMIT);
		assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
		assert!(!shown.contains("warning"), "{shown}");
		assert_eq!(project.line_count("tool.log"), 1, "{shown}");
	}
}

fn project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.tool("typos", "cat *.txt >>\"$top/tool.log\"");
	project.write("a.txt", "a\n");
	project
}

#[test]
fn configuration_above_the_repository_is_no_moved_input_of_a_commit() {
	let mut project = project(PRESET);
	let cache = TempDir::new().unwrap();
	project.set("CHECK_CACHE_DIR", cache.path());
	fs::write(project.path("typos.toml"), "").unwrap();
	project.commit("text");

	assert_judged_once(&project);
}

#[test]
fn configuration_in_a_submodule_is_no_moved_input_of_a_commit() {
	let project = project("[check.typos]\nconfig = \"sub/typos.toml\"\n");
	let library = project.path("library");
	fs::create_dir_all(&library).unwrap();
	fs::write(library.join("typos.toml"), "").unwrap();
	let folder = library.to_str().unwrap();
	project.git(&["-C", folder, "init", "--quiet"]);
	project.git(&["-C", folder, "add", "--all"]);
	project.git(&["-C", folder, "commit", "--quiet", "--message", "library"]);
	project.git(&[
		"-c",
		"protocol.file.allow=always",
		"submodule",
		"--quiet",
		"add",
		folder,
		"sub",
	]);
	project.commit("text");

	assert_judged_once(&project);
}

#[test]
fn link_that_is_led_into_the_copy_is_no_moved_input() {
	let project = project(COMMAND);
	project.write("real", "");
	symlink(project.root().join("real"), project.root().join("b.txt")).unwrap();
	project.commit("text");
	project.write("real", "dirty\n");

	assert_judged_once(&project);
}

#[test]
fn link_still_leads_into_the_copy_once_it_is_filled_again() {
	let project = Project::new(
		"[check.innocent]\ncommand = [\"innocent\"]\ninput = [\"*.txt\"]\n\n[check.spoiler]\ncommand = [\"spoiler\"]\ninput = [\"*.txt\"]\n",
	);
	project.tool(
		"innocent",
		"echo run >>\"$top/tool.log\"; if mkdir \"$top/first\"; then echo go >\"$top/started\"; read -r _ <\"$top/gate\"; fi; ! grep --quiet bad a.txt b.txt",
	);
	project.tool(
		"spoiler",
		"if mkdir \"$top/spoiled\"; then read -r _ <\"$top/started\"; echo bad >a.txt; echo go >\"$top/gate\"; else echo bad >a.txt; fi",
	);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project.write("a.txt", "good\n");
	project.write("real", "good\n");
	symlink(project.root().join("real"), project.root().join("b.txt")).unwrap();
	project.commit("good");
	project.write("real", "bad\n");
	let shown = project.shown(&["run", "full", "--jobs", "4", "--commit", "HEAD"]);

	assert!(shown.contains("KO spoiler"), "{shown}");
	assert!(!shown.contains("KO innocent"), "{shown}");
	assert_eq!(project.line_count("tool.log"), 2, "{shown}");
}
