use std::fs;
use std::os::unix::fs::symlink;

use crate::project::Project;

const FORCED: [&str; 4] = ["run", "full", "staged", "force"];
const OWN: &str = "[check.a]\ncommand = [\"tool\"]\n";
const SITE: &str = ".venv/lib/python3.13/site-packages";
const STAGED: [&str; 3] = ["run", "full", "staged"];
const TY: &str = "[check.ty]\n";

fn project_of(setting: &str, program: &str, body: &str) -> Project {
	let project = Project::new(setting);
	project.tool(program, body);
	project.write(".gitignore", ".venv/\n");
	project.write(".venv/pyvenv.cfg", "");
	project.write(".venv/bin/python", "");
	project.write(&format!("{SITE}/six.py"), "1\n");
	project.write("src/app.py", "one\n");
	project.write("test.py", "import app\n");
	project.commit("environment");
	project
}

fn with_partial_stage(setting: &str, program: &str, body: &str) -> Project {
	let project = project_of(setting, program, body);
	project.write("src/app.py", "two\n");
	project.git(&["add", "src/app.py"]);
	project.write("src/app.py", "three\n");
	project
}

fn imported_by_path_file(project: &Project) {
	let source = project.root().join("src");
	project.write(&format!("{SITE}/own.pth"), source.to_str().unwrap());
}

#[track_caller]
fn assert_ends(project: &Project, argument_list: &[&str], code: i32, text_list: &[&str]) {
	let shown = project.shown(argument_list);
	assert!(shown.ends_with(&format!("exit Some({code})\n")), "{shown}");
	for text in text_list {
		assert!(shown.contains(text), "{shown}");
	}
}

#[test]
fn copy_holds_the_environment_and_is_clean() {
	let project = with_partial_stage(
		OWN,
		"tool",
		&format!(
			"[ ! . -ef \"$top/work\" ] && [ -f {SITE}/six.py ] && [ ! -L .venv ] && [ -z \"$(git status --porcelain)\" ]"
		),
	);
	assert_ends(&project, &STAGED, 0, &["OK"]);
}

#[test]
fn code_of_the_commit_wins_over_an_editable_install() {
	let project = with_partial_stage(
		OWN,
		"tool",
		"[ \"$(<\"${PYTHONPATH##*:}/app.py\")\" = two ]",
	);
	imported_by_path_file(&project);
	assert_ends(&project, &STAGED, 0, &["OK"]);
}

#[test]
fn other_code_of_the_worktree_is_no_pass_and_no_failure_of_the_commit() {
	for body in [
		"[ -f \"$top/work/src/app.py\" ]",
		"read -r _ <\"$top/work/src/app.py\"",
		"read -r _ <\"$top/work/src/app.py\"; exit 1",
	] {
		let project = with_partial_stage(OWN, "tool", body);
		for _ in 0..2_u8 {
			assert_ends(
				&project,
				&STAGED,
				1,
				&[
					"error: used src/app.py of the worktree, not of the commit",
					"[check.a] env = { PYTHONPATH = \"{root}/src\" }",
				],
			);
		}
	}
}

#[test]
fn file_of_the_worktree_with_the_content_of_the_commit_counts_as_that_file() {
	let project = with_partial_stage(OWN, "tool", "read -r _ <\"$top/work/test.py\"");
	assert_ends(&project, &STAGED, 0, &["OK"]);
}

#[test]
fn write_into_the_worktree_or_its_environment_is_refused() {
	for (path, told, help) in [
		(
			".venv/own.pth",
			"tried to change .venv of the worktree: own.pth",
			"take the install out of the command",
		),
		(
			"src/app.py",
			"tried to change src/app.py of the worktree",
			"write {root} where the command names the worktree",
		),
	] {
		let body = format!("echo own >\"$top/work/{path}\"; true");
		let project = with_partial_stage(OWN, "tool", &body);
		assert_ends(&project, &STAGED, 1, &[told, help]);
		assert!(!project.root().join(".venv/own.pth").exists(), "{path}");
		assert_eq!(
			fs::read_to_string(project.root().join("src/app.py")).unwrap(),
			"three\n"
		);
	}
}

#[test]
fn write_through_the_links_of_the_copy_is_refused_except_compiled_code() {
	let project = with_partial_stage(OWN, "tool", &format!("echo 2 >{SITE}/six.py; true"));
	assert_ends(
		&project,
		&STAGED,
		1,
		&["tried to change .venv of the worktree: lib/python3.13/site-packages/six.py"],
	);
	let compiled = with_partial_stage(
		OWN,
		"tool",
		&format!("mkdir -p {SITE}/__pycache__ && echo 2 >{SITE}/__pycache__/six.pyc"),
	);
	assert_ends(&compiled, &STAGED, 0, &["OK"]);
	assert!(
		compiled
			.root()
			.join(SITE)
			.join("__pycache__/six.pyc")
			.exists()
	);
}

#[test]
fn write_into_an_environment_outside_of_the_worktree_is_refused() {
	let mut project =
		with_partial_stage(OWN, "tool", "echo own >\"$VIRTUAL_ENV/lib/own.pth\"; true");
	let outside = project.path("elsewhere");
	fs::create_dir_all(outside.join("lib/python3.13/site-packages")).unwrap();
	fs::create_dir_all(outside.join("bin")).unwrap();
	fs::write(outside.join("bin/python"), "").unwrap();
	fs::write(outside.join("pyvenv.cfg"), "").unwrap();
	fs::remove_dir_all(project.root().join(".venv")).unwrap();
	project.set("VIRTUAL_ENV", &outside);
	assert_ends(
		&project,
		&STAGED,
		1,
		&["tried to change ", "elsewhere: lib/own.pth"],
	);
	assert!(!outside.join("lib/own.pth").exists());
}

#[test]
fn without_a_trace_an_own_command_runs_in_the_worktree_that_is_the_commit() {
	let mut project = project_of(OWN, "tool", "[ . -ef \"$top/work\" ]");
	project.trace_each_run();
	project.write("src/app.py", "two\n");
	project.git(&["add", "src/app.py"]);
	assert_ends(&project, &STAGED, 0, &["OK"]);
}

#[test]
fn without_a_trace_an_edit_of_the_worktree_is_told_instead_of_a_verdict() {
	for (setting, program, name) in [(OWN, "tool", "a"), (TY, "ty", "ty")] {
		let mut project = with_partial_stage(setting, program, "exit 0");
		project.tool("python3", "exit 0");
		project.trace_each_run();
		project.write("new.py", "");
		let told = format!("not judged: {name} needs .venv, 2 edits are not in the commit, and ");
		assert_ends(
			&project,
			&FORCED,
			1,
			&[
				&told,
				" cannot keep them apart",
				"git stash push --keep-index --include-untracked, commit, then git stash pop",
			],
		);
	}
}

#[test]
fn without_a_trace_a_preset_that_follows_no_import_runs_in_the_copy() {
	let mut project = with_partial_stage(
		"[check.ruff]\n",
		"ruff",
		"[ ! . -ef \"$top/work\" ] && [ \"$(<src/app.py)\" = two ]",
	);
	project.trace_each_run();
	assert_ends(&project, &STAGED, 0, &["OK"]);
}

#[test]
fn program_named_by_its_path_in_the_environment_finds_its_packages() {
	let project = with_partial_stage(
		"[check.a]\ncommand = [\".venv/bin/python\"]\n",
		"tool",
		&format!("[ -L .venv/bin/python ] && [ -L .venv/bin ] && read -r _ <{SITE}/six.py"),
	);
	let program = project.root().join(".venv/bin/python");
	fs::remove_file(&program).unwrap();
	symlink("../../../bin/tool", &program).unwrap();
	assert_ends(&project, &STAGED, 0, &["OK 1|0/1"]);
	assert_ends(&project, &STAGED, 0, &["CACHE 1"]);
	assert!(program.is_symlink());
}
