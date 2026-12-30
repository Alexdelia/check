use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use assert_cmd::Command;

use crate::project::{Ended, Project, SETTING, ended};

const CLIMBING: &str = r#"[check.climb]
command = ["bash", "-c", "place=$PWD; while [[ -n $place ]]; do place=${place%/*}; [[ -e $place/tool.toml ]] && exit 0; done; exit 1"]
input = ["data.txt"]
"#;
const READ_ONLY: u32 = 0o555;
const WARNING: &str = "cannot write in the cache folder";
const WRITABLE: u32 = 0o755;

fn homeless(mut command: Command) -> Command {
	let _: &mut Command = command
		.env_remove("CHECK_CACHE_DIR")
		.env_remove("HOME")
		.env_remove("XDG_CACHE_HOME");
	command
}

fn is_stored(ended: &Ended) -> bool {
	ended.code == Some(0_i32) && ended.output.contains("OK 0|0/0 CACHE 3")
}

fn run(project: &Project, directory: &Path, argument_list: &[&str]) -> Ended {
	ended(homeless(project.command(directory)).args(argument_list))
}

fn told_count(ended: &Ended) -> usize {
	[&ended.output, &ended.error]
		.iter()
		.map(|text| text.matches("warning: ").count())
		.sum()
}

#[test]
fn without_a_home_results_are_kept_in_the_folder_of_git() {
	let project = Project::sample();
	let first = run(&project, &project.root(), &["--full"]);
	assert_eq!(first.code, Some(0_i32), "{first:?}");
	assert_eq!(told_count(&first), 0, "{first:?}");
	let second = run(&project, &project.root(), &["--full"]);
	assert!(is_stored(&second), "{second:?}");
	assert!(project.root().join(".git/check/verdict").is_dir());
	assert_eq!(project.git_end(&["status", "--porcelain"]).output, "");
	let status = run(&project, &project.root(), &["cache"]);
	assert!(status.output.contains(".git/check/verdict"), "{status:?}");
	let doctor = run(&project, &project.root(), &["doctor"]);
	assert_eq!(doctor.code, Some(0_i32), "{doctor:?}");
}

#[test]
fn a_home_that_cannot_be_written_counts_as_none() {
	let project = Project::sample();
	let home = project.outside("home");
	fs::set_permissions(&home, Permissions::from_mode(READ_ONLY)).expect("not changed");
	let run = || {
		ended(
			homeless(project.command(&project.root()))
				.arg("--full")
				.env("HOME", &home),
		)
	};
	let first = run();
	let second = run();
	fs::set_permissions(&home, Permissions::from_mode(WRITABLE)).expect("not changed");
	assert_eq!(told_count(&first), 0, "{first:?}");
	assert!(is_stored(&second), "{second:?}");
}

#[test]
fn worktrees_without_a_home_share_what_is_stored() {
	let project = Project::sample();
	let linked = project.outside("linked");
	let linked_name = linked.to_str().expect("not text");
	project.git(&["worktree", "add", "--quiet", "-b", "check", linked_name]);
	assert_eq!(
		run(&project, &project.root(), &["--full"]).code,
		Some(0_i32)
	);
	let other = run(&project, &linked, &["--full"]);
	assert!(is_stored(&other), "{other:?}");
	assert_eq!(project.git_end(&["fsck", "--strict"]).code, Some(0_i32));
}

#[test]
fn a_commit_without_a_home_is_judged() {
	let project = Project::sample();
	assert_eq!(project.check(&["hook", "install"]).code, Some(0_i32));
	let commit = |text: &str| {
		project.write("data.txt", text);
		project.git(&["add", "data.txt"]);
		ended(
			homeless(project.sandboxed(Command::new("git"), &project.root())).args([
				"commit",
				"--message",
				"change",
			]),
		)
	};
	let refused = commit("<<<<<<< a\n=======\n>>>>>>> b\n");
	assert_eq!(refused.code, Some(1_i32), "{refused:?}");
	assert!(refused.error.contains("data.txt:1"), "{refused:?}");
	let passed = commit("allowed\n");
	assert_eq!(passed.code, Some(0_i32), "{passed:?}");
}

#[test]
fn without_a_home_and_without_git_nothing_is_stored_and_1_warning_says_so() {
	let project = Project::bare(&[("check.toml", SETTING), ("data.txt", "fine\n")]);
	for _ in 0_u8..2 {
		let passed = run(&project, &project.root(), &["--full"]);
		assert_eq!(passed.code, Some(0_i32), "{passed:?}");
		assert!(passed.output.contains("OK 3|0/3"), "{passed:?}");
		assert_eq!(told_count(&passed), 1, "{passed:?}");
		let told = format!(
			"{output}{error}",
			error = passed.error,
			output = passed.output
		);
		assert!(told.contains(WARNING), "{told}");
		assert!(told.contains("set CHECK_CACHE_DIR"), "{told}");
	}
	project.write("data.txt", "forbidden\n");
	let failed = run(&project, &project.root(), &["--full"]);
	assert_eq!(failed.code, Some(1_i32), "{failed:?}");
	let cache = run(&project, &project.root(), &["cache"]);
	assert_eq!(cache.code, Some(64_i32), "{cache:?}");
	assert!(cache.error.contains("CHECK_CACHE_DIR"), "{cache:?}");
}

#[test]
fn a_folder_that_was_chosen_is_never_replaced() {
	let project = Project::sample();
	project.write("file", "x\n");
	let chosen = ended(
		project
			.command(&project.root())
			.arg("--full")
			.env("CHECK_CACHE_DIR", project.root().join("file/below")),
	);
	assert_eq!(chosen.code, Some(0_i32), "{chosen:?}");
	assert_eq!(told_count(&chosen), 1, "{chosen:?}");
	assert!(!project.root().join(".git/check").exists());
}

#[test]
fn a_commit_without_a_home_never_sees_the_files_beside_it() {
	let project = Project::new(&[("check.toml", CLIMBING), ("data.txt", "fine\n")]);
	project.write("tool.toml", "");
	project.write("data.txt", "staged\n");
	project.git(&["add", "data.txt"]);
	let with_home = project.check(&["--staged", "--full"]);
	assert_eq!(with_home.code, Some(1_i32), "{with_home:?}");

	let staged = run(&project, &project.root(), &["--staged", "--full"]);

	assert_eq!(staged.code, Some(1_i32), "{staged:?}");
	let kept = fs::read_dir(project.outside("tmp"))
		.expect("no folder")
		.map(|entry| entry.expect("no entry"))
		.find(|entry| entry.file_name().to_string_lossy().ends_with(".snapshot"))
		.expect("no snapshot");
	let mode = kept.metadata().expect("no metadata").permissions().mode();
	assert_eq!(mode & 0o777, 0o700);

	let status = run(&project, &project.root(), &["cache"]);
	assert!(status.output.contains(".snapshot"), "{status:?}");
	let clean = run(&project, &project.root(), &["cache", "clean"]);
	assert_eq!(clean.code, Some(0_i32), "{clean:?}");
	assert!(!kept.path().exists(), "{clean:?}");
}
