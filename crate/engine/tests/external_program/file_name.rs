use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;

use crate::project::Project;
use crate::word::word_project;

fn whole_project() -> Project {
	let project = Project::new(
		"[check.a]\ncommand = [\"listed\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n",
	);
	project.tool(
		"listed",
		"echo run >>\"$top/listed.log\"; test ! -e b.txt || exit 1",
	);
	project
}

#[test]
fn new_renamed_and_deleted_files_are_judged_again() {
	let project = whole_project();
	project.write("a.txt", "a\n");
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	project.write("b.txt", "b\n");
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	fs::rename(project.root().join("b.txt"), project.root().join("c.txt")).unwrap();
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	fs::remove_file(project.root().join("c.txt")).unwrap();
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("listed.log"), 3);
}

#[test]
fn file_deleted_on_disk_only_is_not_given_to_the_tool() {
	let project = word_project();
	project.write("a.txt", "bad\n");
	project.commit("bad");
	fs::remove_file(project.root().join("a.txt")).unwrap();

	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("word.log"), 0);
}

#[test]
fn odd_file_name_is_judged_like_any_other() {
	for name in [&b"a b.txt"[..], b"-n.txt", b"\xff.txt", b"line\nbreak.txt"] {
		let project = word_project();
		fs::write(project.root().join(OsStr::from_bytes(name)), "bad\n").unwrap();

		assert_eq!(
			project.code(&["run"]),
			1_i32,
			"{name}",
			name = String::from_utf8_lossy(name)
		);
	}
}

#[test]
fn repository_variables_of_a_hook_do_not_reach_the_tool() {
	let mut project = Project::new(
		"[check.a]\ncommand = [\"told\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n",
	);
	project.tool(
		"told",
		"echo \"${GIT_DIR-none} ${GIT_INDEX_FILE-none} ${GIT_WORK_TREE-none}\" >\"$top/told.log\"",
	);
	project.set("GIT_DIR", project.root().join(".git"));
	project.set("GIT_INDEX_FILE", ".git/index");

	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(
		fs::read_to_string(project.path("told.log")).unwrap(),
		"none none none\n"
	);
}
