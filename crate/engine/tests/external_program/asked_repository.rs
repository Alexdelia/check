use crate::hook_project::{commit, hook};
use crate::project::{Project, engine_program};

const BY_HAND: [&str; 2] = ["run", "full"];
const COMMIT: [&str; 4] = ["run", "full", "--commit", "HEAD"];
const COMMIT_BEFORE: [&str; 4] = ["run", "full", "--commit", "HEAD~1"];
const SETTING: &str = "[check.a]\ncommand = [\"asks\"]\nstage = \"commit\"\n";

fn asking(question: &str) -> Project {
	let project = Project::new(SETTING);
	project.tool(
		"asks",
		&format!("echo run >>\"$top/tool.log\"; {question}"),
	);
	project.write("a.txt", "1\n");
	project.commit("first");
	project
}

fn assert_runs(project: &Project, argument_list: &[&str], code: i32, count: usize) {
	let shown = project.shown(argument_list);
	assert!(shown.ends_with(&format!("exit Some({code})\n")), "{shown}");
	assert_eq!(project.line_count("tool.log"), count, "{shown}");
}

#[test]
fn other_index_file_is_the_one_a_check_is_told() {
	let project = asking("test -z \"$(git diff --cached --name-only)\"");
	project.write("b.txt", "1\n");
	project.commit("second");
	project.write("b.txt", "2\n");
	hook(
		&project,
		"pre-commit",
		&format!(
			"exec {program} hook pre-commit",
			program = engine_program().display()
		),
	);
	assert_runs(&project, &BY_HAND, 0, 1);
	for argument_list in [["--all"], ["b.txt"]] {
		let captured = commit(&project, &argument_list);
		let shown = project.masked(&captured);
		assert_eq!(captured.code, Some(1_i32), "{argument_list:?} {shown}");
	}
	assert_runs(&project, &BY_HAND, 0, project.line_count("tool.log"));
}

#[test]
fn other_commit_with_the_same_files_is_the_one_a_check_is_told() {
	let project = asking("test \"$(git log -1 --format=%s)\" = second");
	project.git(&["commit", "--quiet", "--allow-empty", "--message", "second"]);
	assert_runs(&project, &BY_HAND, 0, 1);
	assert_runs(&project, &COMMIT, 0, 1);
	assert_eq!(project.code(&COMMIT_BEFORE), 1_i32);
}

fn dirty(question: &str) -> Project {
	let project = asking(question);
	project.write("a.txt", "dirty\n");
	project
}

#[test]
fn copy_of_the_files_answers_what_git_is_asked() {
	let project = dirty(
		"test \"$(git rev-parse --abbrev-ref HEAD)\" = topic && test \"$(git log --oneline | wc -l)\" = 2 && git tag --list | grep --quiet v1 && git describe --tags",
	);
	project.git(&["tag", "v1", "HEAD~1"]);
	let shown = project.shown(&COMMIT);
	assert!(!shown.contains("warning"), "{shown}");
	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
}

#[test]
fn pass_of_a_check_that_asked_what_the_copy_does_not_have_is_none() {
	let project = dirty("git reflog exists refs/heads/topic || true");
	for count in 1..3 {
		let shown = project.shown(&COMMIT);
		assert!(
			shown.contains(
				"it asked git for .git/logs/refs/heads/topic, which a copy of the files does not have"
			),
			"{shown}"
		);
		assert!(shown.contains("run it by hand: check a"), "{shown}");
		assert!(!shown.ends_with("exit Some(0)\n"), "{shown}");
		assert_eq!(project.line_count("tool.log"), count, "{shown}");
	}
	assert_runs(&project, &BY_HAND, 0, 3);
	assert_runs(&project, &BY_HAND, 0, 3);
}

#[test]
fn what_a_check_writes_in_the_copy_is_no_open_question() {
	let project = dirty(
		"git config user.name own && git config user.email own@example.invalid && git commit --quiet --allow-empty --message own && git tag own && git branch own && git log --all >/dev/null",
	);
	let shown = project.shown(&COMMIT);
	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
	assert!(!shown.contains("which a copy"), "{shown}");
	assert_eq!(project.run("git", &["tag", "--list"]).stdout, b"");
	assert_eq!(project.run("git", &["config", "--get", "--default=", "user.name"]).stdout, b"\n");
}
