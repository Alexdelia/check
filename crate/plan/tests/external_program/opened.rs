use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};

use plan::Whole;

use crate::sandbox::Sandbox;

const SETTING: &str = "[check.each]\ncommand = [\"tool\"]\nfile = [\"*.txt\"]\ninput = []\n[check.all]\ncommand = [\"tool\"]\ninput = [\"*.txt\"]\n";
const FILE_LIST: [(&str, &str); 3] = [("a.txt", "a"), ("b.txt", "b"), ("note.md", "n")];

fn whole(setting: &str) -> Sandbox {
	let mut sandbox = Sandbox::new(setting, &FILE_LIST);
	sandbox.option.full = true;
	sandbox.pass();
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run []", "all passed 1 run []"]
	);
	sandbox
}

#[test]
fn branch_judges_what_it_changed() {
	let sandbox = Sandbox::new(SETTING, &FILE_LIST);
	let empty = sandbox.plan();
	assert!(empty.scope.is_empty());
	assert_eq!(empty.scope.base.as_deref(), Some("main"));
	assert_eq!(sandbox.outcome(), ["each Untouched", "all Untouched"]);

	sandbox.write("note.md", "2");
	assert_eq!(
		sandbox.outcome(),
		["each Untouched", "all passed 0 run [project]"]
	);
	sandbox.write("a.txt", "2");
	let changed = ["each passed 0 run [a.txt]", "all passed 0 run [project]"];
	assert_eq!(sandbox.outcome(), changed);
	sandbox.pass();
	let passed = ["each passed 1 run []", "all passed 1 run []"];
	assert_eq!(sandbox.outcome(), passed);
	sandbox.commit("second");
	assert_eq!(sandbox.outcome(), passed);

	sandbox.git(&["switch", "--quiet", "main"]);
	assert_eq!(sandbox.plan().scope.whole, Some(Whole::DefaultBranch));
}

#[test]
fn worktree_of_the_same_content_runs_nothing() {
	let sandbox = whole(SETTING);
	let other = sandbox.in_worktree("some/where/else");
	assert_eq!(
		other.outcome(),
		["each passed 2 run []", "all passed 1 run []"]
	);
	other.write("a.txt", "2");
	assert_eq!(
		other.outcome(),
		["each passed 1 run [a.txt]", "all passed 0 run [project]"]
	);
}

#[test]
fn upgraded_program_runs_everything_again() {
	let sandbox = whole(SETTING);
	sandbox.program("other", "2");
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run []", "all passed 1 run []"]
	);
	sandbox.program("tool", "2");
	assert_eq!(
		sandbox.outcome(),
		[
			"each passed 0 run [a.txt b.txt]",
			"all passed 0 run [project]"
		]
	);
}

#[test]
fn mode_and_kind_of_a_file_count() {
	let sandbox = whole(SETTING);
	let path = sandbox.root.join("a.txt");
	fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();
	assert_eq!(
		sandbox.outcome(),
		["each passed 1 run [a.txt]", "all passed 0 run [project]"]
	);
	fs::remove_file(&path).unwrap();
	assert_eq!(
		sandbox.outcome(),
		["each passed 1 run []", "all passed 0 run [project]"]
	);
	symlink("b.txt", &path).unwrap();
	assert_eq!(
		sandbox.outcome(),
		["each passed 1 run []", "all passed 0 run [project]"]
	);
}

#[test]
fn caller_that_differs_in_what_no_check_sees_runs_nothing() {
	let mut sandbox = whole(SETTING);
	drop(
		sandbox
			.caller
			.variable_map
			.insert("SECRET_OF_THE_TERMINAL".into(), "1".into()),
	);
	fs::create_dir_all(sandbox.root.join("below")).unwrap();
	sandbox.caller.directory = sandbox.root.join("below");
	let text = fs::read(sandbox.root.join("a.txt")).unwrap();
	fs::write(sandbox.root.join("a.txt"), text).unwrap();
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run []", "all passed 1 run []"]
	);
}

#[test]
fn ignored_file_counts_only_when_it_is_named() {
	let sandbox = whole(&SETTING.replace(
		"command = [\"tool\"]\ninput = [\"*.txt\"]",
		"command = [\"tool\"]\ninput = [\"*.txt\", \"local.cfg\"]",
	));
	sandbox.write(".gitignore", "local.cfg\n*.log.txt\n");
	sandbox.pass();
	sandbox.write("x.log.txt", "ignored");
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run []", "all passed 1 run []"]
	);
	sandbox.write("local.cfg", "1");
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run []", "all passed 0 run [project]"]
	);
}

#[test]
fn untracked_file_counts_for_a_command_of_ones_own() {
	let sandbox = whole(SETTING);
	sandbox.write("new.txt", "n");
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run [new.txt]", "all passed 0 run [project]"]
	);
	sandbox.pass();
	sandbox.git(&["add", "new.txt"]);
	assert_eq!(
		sandbox.outcome(),
		["each passed 3 run []", "all passed 1 run []"]
	);
}

#[test]
fn folder_without_git_is_judged_whole() {
	let sandbox = Sandbox::without_git();
	sandbox.write("check.toml", SETTING);
	sandbox.write("a.txt", "a");
	sandbox.program("tool", "1");
	assert_eq!(sandbox.plan().scope.whole, Some(Whole::NoGit));
	assert_eq!(
		sandbox.outcome(),
		["each passed 0 run [a.txt]", "all passed 0 run [project]"]
	);
}
