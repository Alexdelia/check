use std::fs;

use insta::assert_snapshot;

use crate::project::Project;

const TWO_FILE: &str =
	"[check.a]\ncommand = [\"seen\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n";

#[test]
fn nix_check_warns_about_the_input_that_nix_does_not_see() {
	let project = Project::new(
		"[check.a]\ncommand = [\"nix\", \"build\"]\nmarker = \"check.toml\"\ninput = [\"**/*.nix\"]\n",
	);
	project.tool("nix", "exit 0");
	project.write("flake.nix", "{ }\n");
	project.git(&["add", "flake.nix"]);
	project.write("module/b.nix", "{ }\n");

	assert_snapshot!("nix_untracked", project.shown(&["run", "full"]));
	project.git(&["add", "--intent-to-add", "module/b.nix"]);
	assert_snapshot!("nix_tracked", project.shown(&["run", "full"]));
}

#[test]
fn staged_run_judges_the_index_in_a_snapshot() {
	let project = Project::new(TWO_FILE);
	project.tool(
		"seen",
		"cat a.txt >>\"$top/seen.log\"; pwd >>\"$top/place.log\"",
	);
	project.write("a.txt", "staged\n");
	project.git(&["add", "a.txt"]);
	project.write("a.txt", "worktree\n");
	project.write("b.txt", "untracked\n");

	assert_eq!(project.code(&["run", "staged"]), 0_i32);
	assert_eq!(
		fs::read_to_string(project.path("seen.log")).unwrap(),
		"staged\n"
	);
	let place = fs::read_to_string(project.path("place.log")).unwrap();
	assert_ne!(place.trim(), project.root().to_str().unwrap());
	assert!(!project.root().join("target").exists());
}

#[test]
fn staged_run_uses_the_worktree_when_it_holds_the_same_input() {
	let project = Project::new(TWO_FILE);
	project.tool("seen", "pwd >>\"$top/place.log\"");
	project.write("a.txt", "a\n");
	project.git(&["add", "a.txt"]);
	project.write("other.md", "not read\n");

	assert_eq!(project.code(&["run", "staged"]), 0_i32);
	assert_eq!(project.code(&["run"]), 0_i32);
	assert_eq!(
		fs::read_to_string(project.path("place.log")).unwrap(),
		format!("{root}\n", root = project.root().display())
	);
}

#[test]
fn commit_run_judges_that_commit() {
	let project = Project::new(TWO_FILE);
	project.tool("seen", "grep -q good a.txt");
	project.write("a.txt", "good\n");
	project.commit("good");
	project.write("a.txt", "bad\n");
	project.commit("bad");
	project.write("a.txt", "good\n");

	assert_eq!(project.code(&["run", "--commit", "HEAD~1"]), 0_i32);
	assert_eq!(project.code(&["run", "--commit", "HEAD"]), 1_i32);
	assert_eq!(project.code(&["run"]), 0_i32);
}

#[test]
fn unknown_commit_is_a_usage_error() {
	assert_snapshot!(
		"unknown_commit",
		Project::new(TWO_FILE).shown(&["run", "--commit", "nowhere"])
	);
}
