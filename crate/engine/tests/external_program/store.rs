use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use insta::assert_snapshot;

use crate::project::Project;
use crate::word::word_project;

fn garble(folder: &Path) {
	for entry in fs::read_dir(folder).unwrap() {
		let path = entry.unwrap().path();
		if path.is_dir() {
			garble(&path);
		} else {
			fs::write(path, "\u{0}garbage\n").unwrap();
		}
	}
}

#[test]
fn input_that_the_check_changes_inside_a_snapshot_is_red_and_never_stored() {
	let project = Project::new(
		"[check.a]\ncommand = [\"writer\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n",
	);
	project.tool("writer", "pwd >>\"$top/writer.log\"; echo more >>a.txt");
	project.write("a.txt", "a\n");
	project.commit("text");
	project.write("a.txt", "other\n");

	for count in 1..=2 {
		assert_eq!(project.code(&["run", "full", "--commit", "HEAD"]), 1_i32);
		assert_eq!(project.line_count("writer.log"), count);
	}
	let place = fs::read_to_string(project.path("writer.log")).unwrap();
	assert!(!place.contains(project.root().to_str().unwrap()));
	assert_eq!(
		fs::read_to_string(project.root().join("a.txt")).unwrap(),
		"other\n"
	);
}

#[test]
fn file_the_check_does_not_read_may_change_during_the_run() {
	let project = Project::new(
		"[check.a]\ncommand = [\"writer\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n",
	);
	project.tool("writer", "echo run >>\"$top/writer.log\"; echo more >>a.md");
	project.write("a.txt", "a\n");

	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("writer.log"), 1);
}

#[test]
fn input_put_back_before_the_end_is_still_seen() {
	let project = Project::new(
		"[check.a]\ncommand = [\"writer\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n",
	);
	project.tool(
		"writer",
		"echo run >>\"$top/writer.log\"; echo good >a.txt; echo bad >a.txt",
	);
	project.write("a.txt", "bad\n");

	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("writer.log"), 2);
}

#[test]
fn cache_folder_that_refuses_writes_costs_1_warning_and_no_verdict() {
	let project = Project::new(
		"preset = [\"final-newline\"]\n\n[check.a]\ncommand = [\"cargo\", \"word\"]\nfile = [\"*.txt\"]\ninput = []\n\n[check.b]\ncommand = [\"cargo\", \"word\"]\nfile = [\"*.txt\"]\ninput = []\n",
	);
	project.tool("cargo", "! grep bad a.txt");
	project.write("a.txt", "good\n");
	let cache = project.path("cache");
	fs::create_dir_all(&cache).unwrap();
	fs::set_permissions(&cache, Permissions::from_mode(0o555)).unwrap();

	let shown = project.shown(&["run"]);
	project.write("a.txt", "bad\n");
	let red = project.code(&["run"]);
	fs::set_permissions(&cache, Permissions::from_mode(0o755)).unwrap();

	assert_snapshot!("read_only_cache", shown);
	assert_eq!(red, 1_i32);
}

#[test]
fn cache_folder_that_cannot_exist_costs_no_verdict() {
	let mut project = word_project();
	project.write("a.txt", "good\n");
	project.write("file", "");
	project.set("CHECK_CACHE_DIR", project.root().join("file/cache"));

	assert_eq!(project.code(&["run"]), 0_i32);
	project.write("a.txt", "bad\n");
	assert_eq!(project.code(&["run"]), 1_i32);
}

#[test]
fn garbage_in_the_store_is_never_a_verdict() {
	let project = word_project();
	project.write("a.txt", "bad\n");
	assert_eq!(project.code(&["run"]), 1_i32);
	garble(&project.path("cache/verdict"));

	assert_eq!(project.code(&["run"]), 1_i32);
	assert_eq!(project.line_count("word.log"), 2);
}

#[test]
fn check_that_is_never_cached_runs_each_time() {
	let project = Project::new(
		"[check.a]\ncommand = [\"counted\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\ncache = false\n",
	);
	project.tool("counted", "echo run >>\"$top/counted.log\"");
	project.write("a.txt", "a\n");

	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("counted.log"), 2);
}

#[test]
fn failure_of_a_network_check_is_never_stored() {
	let project = Project::new(
		"[check.a]\ncommand = [\"remote\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\nnetwork = true\nparser = \"gcc\"\n",
	);
	project.tool(
		"remote",
		"echo run >>\"$top/remote.log\"; echo \"a.txt:1:1: error: refused\"; exit 1",
	);
	project.write("a.txt", "a\n");

	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.line_count("remote.log"), 2);
}

#[test]
fn only_the_changed_file_is_judged_again() {
	let project =
		Project::new("[check.a]\ncommand = [\"named\"]\nfile = [\"*.txt\"]\ninput = []\n");
	project.tool("named", "printf '%s\\n' \"$@\" >>\"$top/named.log\"");
	project.write("a.txt", "a\n");
	project.write("b.txt", "b\n");
	assert_eq!(project.code(&["run"]), 0_i32);
	project.write("b.txt", "c\n");
	assert_eq!(project.code(&["run"]), 0_i32);

	let text = fs::read_to_string(project.path("named.log")).unwrap();
	let mut name_list: Vec<_> = text.lines().collect();
	name_list.sort_unstable();
	assert_eq!(name_list, ["a.txt", "b.txt", "b.txt"]);
}

#[test]
fn file_that_was_only_mentioned_is_judged_again_once_the_culprit_is_repaired() {
	let project = Project::new(
		"[check.a]\ncommand = [\"judge\"]\nfile = [\"*.txt\"]\ninput = []\nbatch = true\nparser = \"gcc\"\n",
	);
	project.tool(
		"judge",
		"echo \"$*\" >>\"$top/judge.log\"\n[[ \" $* \" == *\" a.txt \"* ]] && grep --quiet bad a.txt || exit 0\necho 'a.txt:1: error: bad'\necho 'b.txt:1: error: read by a.txt'\nexit 1",
	);
	project.write("a.txt", "bad\n");
	project.write("b.txt", "good\n");
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.line_count("judge.log"), 1);
	project.write("a.txt", "good\n");

	assert_eq!(project.code(&["run", "full"]), 0_i32);
}
