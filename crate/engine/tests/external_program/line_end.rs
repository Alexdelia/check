use std::fs;

use crate::hook_project::{commit, hook};
use crate::project::{Project, engine_program};

const LOWER: &str = "
for file in \"$@\"; do
	content=$(<\"$file\")
	printf '%s\\n' \"${content,,}\" >\"$file\"
done
";
const SETTING: &str = "
preset = [\"final-newline\"]

[check.lower]
format = [\"lower\"]
file = [\"*.txt\"]
input = []
";
const UNIX: &str = "
for file in \"$@\"; do
	content=$(<\"$file\")
	content=${content//$'\\r'/}
	printf '%s\\n' \"${content,,}\" >\"$file\"
done
";

fn project(attribute: &str) -> Project {
	let project = Project::new(SETTING);
	project.tool("lower", LOWER);
	project.write(".gitattributes", attribute);
	project.commit("attribute");
	hook(
		&project,
		"pre-commit",
		&format!(
			"exec {program} hook pre-commit",
			program = engine_program().display()
		),
	);
	project
}

fn text(project: &Project, name: &str) -> String {
	fs::read_to_string(project.root().join(name)).unwrap()
}

fn assert_committed(project: &Project) {
	let captured = commit(project, &[]);
	assert_eq!(
		captured.code,
		Some(0_i32),
		"{shown}",
		shown = project.masked(&captured)
	);
}

#[test]
fn commit_repairs_a_file_whose_line_ends_git_converts() {
	for attribute in ["*.txt text eol=crlf\n", "* text=auto\n"] {
		let project = project(attribute);
		project.write("a.txt", "LOUD\r\nTWO\r\n");
		project.write("a.md", "one\r\nno end");
		project.git(&["add", "a.txt", "a.md"]);

		assert_committed(&project);

		assert_eq!(project.blob("HEAD:a.txt"), "loud\ntwo\n", "{attribute}");
		assert_eq!(text(&project, "a.txt"), "loud\r\ntwo\r\n", "{attribute}");
		if attribute.starts_with("* ") {
			assert_eq!(project.blob("HEAD:a.md"), "one\nno end\n");
			assert_eq!(text(&project, "a.md"), "one\r\nno end\r\n");
		}
	}
}

#[test]
fn formatter_that_writes_line_feeds_leaves_the_disk_as_it_was() {
	let project = project("* text=auto\n");
	project.git(&["config", "core.autocrlf", "true"]);
	project.git(&["config", "core.safecrlf", "true"]);
	project.tool("lower", UNIX);
	project.write("a.txt", "LOUD\r\nTWO\r\n");
	project.git(&["add", "a.txt"]);

	drop(commit(&project, &[]));

	assert_eq!(project.blob(":a.txt"), "loud\ntwo\n");
	assert_eq!(text(&project, "a.txt"), "loud\r\ntwo\r\n");
}

#[test]
fn commit_repairs_a_file_that_a_filter_or_an_id_changes() {
	let project = project("*.txt ident filter=star\n");
	project.git(&["config", "filter.star.clean", "tr -d '*'"]);
	project.write("a.txt", "LOUD ** $Id: 0123 $\n");
	project.git(&["add", "a.txt"]);

	assert_committed(&project);

	assert_eq!(project.blob("HEAD:a.txt"), "loud  $id: 0123 $\n");
	assert_eq!(text(&project, "a.txt"), "loud ** $id: 0123 $\n");
}

#[test]
fn edit_after_the_add_is_neither_committed_nor_lost() {
	let project = project("*.txt text eol=crlf\n");
	project.write("a.txt", "LOUD\r\n");
	project.git(&["add", "a.txt"]);
	project.write("a.txt", "LOUD\r\nMINE\r\n");

	assert_eq!(commit(&project, &[]).code, Some(1_i32));

	assert_eq!(project.blob(":a.txt"), "LOUD\n");
	assert_eq!(text(&project, "a.txt"), "LOUD\r\nMINE\r\n");
}

#[test]
fn repair_of_the_worktree_keeps_the_line_ends_git_writes() {
	let project = project("*.md text eol=crlf\n*.lf text eol=lf\n");
	project.write("a.md", "one\r\nno end");
	project.write("mixed.md", "one\ntwo\r\nno end");
	project.write("a.lf", "one\ntwo\r\nno end");
	project.write("plain", "one\ntwo\r\nno end");

	assert_eq!(project.code(&["run", "fix"]), 0_i32);

	assert_eq!(text(&project, "a.md"), "one\r\nno end\r\n");
	assert_eq!(text(&project, "mixed.md"), "one\r\ntwo\r\nno end\r\n");
	assert_eq!(text(&project, "a.lf"), "one\ntwo\r\nno end\n");
	assert_eq!(text(&project, "plain"), "one\ntwo\r\nno end\n");
}
