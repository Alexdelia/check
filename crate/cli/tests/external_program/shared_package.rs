use std::env;
use std::fs;
use std::path::Path;

use assert_cmd::Command;

use crate::found_environment::{committed, installed, short_path};
use crate::project::{Ended, Project, ended, program_on_path};

const ASIDE: &str = "git stash store $(git stash create) && git restore :/, commit, \
	then git restore --source=stash :/";
const IMPORTED: &str = "not judged: .venv imports src of the worktree, not of the commit";
const MOVING_SETTING: &str = "\
[check.sync]
command = [\"bash\", \"-c\", \"echo 20 >.venv/lib/python3.13/site-packages/six-1.dist-info/RECORD\"]

[check.test]
command = [\"bash\", \"-c\", \"test $(<.venv/lib/python3.13/site-packages/six-1.dist-info/RECORD) = 20\"]
after = [\"sync\"]
";
const SETTING: &str = "[check.own]\ncommand = [\"own-tool\"]\nstage = \"commit\"\n";
const SITE: &str = ".venv/lib/python3.13/site-packages";

fn all_text(ended: &Ended) -> String {
	[ended.output.as_str(), &ended.error].concat()
}

fn hooked(program: &str) -> Project {
	let project = Project::new(&[
		("check.toml", SETTING),
		("data.txt", "one\n"),
		("src/own.py", "one = 1\n"),
		(".gitignore", ".venv\n"),
	]);
	project.write(".venv/pyvenv.cfg", "");
	project.write(".venv/bin/python", "");
	project.write(&format!("{SITE}/other.pth"), "/elsewhere\n");
	let folder = project.fake_program("own-tool", program);
	installed(&project, &folder);
	project
}

fn set_aside(project: &Project) {
	let command = ASIDE.split(", commit,").next().unwrap();
	let told = ended(
		project
			.sandboxed(Command::new(program_on_path("bash")), &project.root())
			.args(["-c", command]),
	);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
}

fn imports_the_worktree(project: &Project) {
	let source = project.root().canonicalize().unwrap().join("src");
	project.write(&format!("{SITE}/own.pth"), source.to_str().unwrap());
}

fn partly_committed(project: &Project, search_path: &Path) -> Ended {
	project.write("src/own.py", "one = 2\n");
	project.git(&["add", "src/own.py"]);
	project.write("src/own.py", "one = 3\n");
	project.git_end_with(search_path, &["commit", "--message", "next"])
}

#[test]
fn commit_is_not_judged_with_the_code_of_the_worktree() {
	let project = hooked("exit 0\n");
	let short = short_path(&project);
	imports_the_worktree(&project);
	let refused = partly_committed(&project, &short);
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
	let text = all_text(&refused);
	assert!(text.contains(IMPORTED) && text.contains(ASIDE), "{text}");
	set_aside(&project);
	let judged = project.git_end_with(&short, &["commit", "--message", "next"]);
	assert_eq!(judged.code, Some(0_i32), "{judged:?}");
	project.git(&["restore", "--source=stash", ":/"]);
	assert_eq!(project.read("src/own.py"), "one = 3\n");
	let whole = committed(&project, "two\n", &short);
	assert_eq!(whole.code, Some(0_i32), "{whole:?}");
}

#[test]
fn check_that_changes_the_environment_from_a_snapshot_fails() {
	let project = hooked("echo \"$PWD\" >\"$VIRTUAL_ENV/lib/python3.13/site-packages/own.pth\"\n");
	let short = short_path(&project);
	let refused = partly_committed(&project, &short);
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
	let text = all_text(&refused);
	assert!(
		text.contains(
			"changed .venv from the copy of the commit: lib/python3.13/site-packages/own.pth"
		),
		"{text}"
	);
	assert!(text.contains("in the worktree: pip install -e ."), "{text}");
}

#[test]
fn failure_names_the_environment_that_was_only_guessed() {
	let project = hooked("exit 1\n");
	fs::rename(
		project.root().join(".venv"),
		project.root().join("venv-docs"),
	)
	.unwrap();
	fs::rename(
		project.outside("fake/own-tool"),
		project.root().join("venv-docs/bin/own-tool"),
	)
	.unwrap();
	let failed = project.check(&["--force"]);
	assert!(
		all_text(&failed).contains("ran in venv-docs, the only environment found"),
		"{failed:?}"
	);
}

#[test]
fn advice_during_a_merge_keeps_the_merge() {
	let project = hooked("exit 0\n");
	let short = short_path(&project);
	imports_the_worktree(&project);
	project.git(&["switch", "--quiet", "--create", "other"]);
	project.write("other.txt", "other\n");
	project.commit();
	project.git(&["switch", "--quiet", "main"]);
	project.write("src/own.py", "one = 3\n");
	let merged = project.git_end_with(&short, &["merge", "--no-ff", "--no-edit", "other"]);
	assert_ne!(merged.code, Some(0_i32), "{merged:?}");
	let text = all_text(&merged);
	assert!(text.contains(IMPORTED) && text.contains(ASIDE), "{text}");
	set_aside(&project);
	let judged = project.git_end_with(&short, &["commit", "--no-edit"]);
	assert_eq!(judged.code, Some(0_i32), "{judged:?}");
	project.git(&["restore", "--source=stash", ":/"]);
	assert_eq!(project.read("src/own.py"), "one = 3\n");
	project.git(&["rev-parse", "--verify", "--quiet", "HEAD^2"]);
}

#[test]
fn commit_beside_an_edit_nothing_imports_is_judged() {
	let project = hooked("exit 0\n");
	let short = short_path(&project);
	imports_the_worktree(&project);
	project.write("todo.txt", "later\n");
	let judged = project.git_end_with(&short, &["commit", "--allow-empty", "--message", "next"]);
	assert_eq!(judged.code, Some(0_i32), "{judged:?}");
	project.write("data.txt", "two\n");
	project.git(&["add", "data.txt"]);
	project.write("src/new.py", "");
	let refused = project.git_end_with(&short, &["commit", "--message", "next"]);
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
	let text = all_text(&refused);
	assert!(
		text.contains("git add src/new.py, or move it away"),
		"{text}"
	);
}

#[test]
fn commit_of_the_past_tells_an_unfinished_merge() {
	let project = hooked("exit 0\n");
	imports_the_worktree(&project);
	project.write("src/own.py", "one = 3\n");
	let judged = ["--commit", "HEAD", "--force"];
	let text = all_text(&project.check(&judged));
	assert!(text.contains("then git stash pop --index"), "{text}");
	project.write(".git/MERGE_HEAD", "");
	let told = all_text(&project.check(&judged));
	assert!(told.contains("commit the merge first"), "{told}");
}

#[test]
fn first_install_into_the_home_from_a_snapshot_fails() {
	let project = hooked(
		"site=\"$HOME/.local/lib/python3.13/site-packages\"
mkdir --parents \"$site\" && pwd >\"$site/own.pth\"\n",
	);
	fs::remove_dir_all(project.root().join(".venv")).unwrap();
	let mut short = short_path(&project).into_os_string();
	short.push(":");
	short.push(env::var_os("PATH").unwrap());
	let refused = partly_committed(&project, Path::new(&short));
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
	let text = all_text(&refused);
	assert!(
		text.contains(".local/lib from the copy of the commit"),
		"{text}"
	);
	let again = project.git_end_with(Path::new(&short), &["commit", "--message", "next"]);
	assert_ne!(again.code, Some(0_i32), "{again:?}");
	assert!(
		all_text(&again).contains(".local/lib imports the copy of the commit, not the worktree"),
		"{again:?}"
	);
}

#[test]
fn pass_with_packages_that_changed_before_its_start_counts_for_what_it_read() {
	let project = Project::new(&[
		("check.toml", MOVING_SETTING),
		("data.txt", "one\n"),
		(".gitignore", ".venv\n"),
	]);
	project.write(".venv/pyvenv.cfg", "");
	project.write(".venv/bin/python", "");
	let record = format!("{SITE}/six-1.dist-info/RECORD");
	project.write(&record, "1\n");
	let told = project.check(&[]);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	assert!(!all_text(&told).contains("not stored"), "{told:?}");
	let stored = project.check(&["test"]);
	assert!(all_text(&stored).contains("CACHE"), "{stored:?}");
	project.write(&record, "1\n");
	let again = project.check(&["test"]);
	assert_ne!(again.code, Some(0_i32), "{again:?}");
}

#[test]
fn edit_of_imported_code_while_a_copy_is_judged_is_seen() {
	let project = hooked("");
	let edited = project.root().join("src/own.py");
	drop(project.fake_program(
		"own-tool",
		&format!("echo 'one = 3' >'{edited}'\n", edited = edited.display()),
	));
	let short = short_path(&project);
	imports_the_worktree(&project);
	project.write("todo.txt", "later\n");
	let refused = project.git_end_with(&short, &["commit", "--allow-empty", "--message", "next"]);
	assert_ne!(refused.code, Some(0_i32), "{refused:?}");
	assert!(all_text(&refused).contains(IMPORTED), "{refused:?}");
}
