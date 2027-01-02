use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use plan::{RecordEnd, RecordedOutcome, RecordedRun};
use trace::{Access, Trace};
use tree::Stamp;
use workspace::Target;

use crate::sandbox::Sandbox;

const LATER: Timestamp = Timestamp::constant(4_000_000_000, 0);
const PASSED: [&str; 1] = ["a passed 1 run []"];
const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\ninput = \"recorded\"\n";

fn keep(sandbox: &Sandbox, path: PathBuf, wanted: Access) -> RecordEnd {
	let access = if path.exists() {
		wanted
	} else {
		Access::Absent
	};
	let workspace = sandbox.workspace(Target::Worktree);
	let plan = sandbox.plan_of(&workspace);
	plan.check_list[0]
		.keep_recorded(&RecordedRun {
			counts_whole_tree: false,
			now: LATER,
			outcome: RecordedOutcome::Passed,
			run_folder_list: &[],
			started: LATER,
			store: &sandbox.store,
			trace: &Trace {
				first_own_map: stamp_map(&path, fs::symlink_metadata(&path)),
				first_seen_map: stamp_map(&path, fs::metadata(&path)),
				access_map: BTreeMap::from([(path, access)]),
				..Trace::default()
			},
			view: &workspace.view(),
		})
		.unwrap()
}

fn stamp_map(path: &Path, found: io::Result<Metadata>) -> BTreeMap<PathBuf, Stamp> {
	found
		.ok()
		.map(|metadata| (path.to_path_buf(), Stamp::of(&metadata)))
		.into_iter()
		.collect()
}

fn outcome_after_each_change(sandbox: &Sandbox, path: &Path, access: Access) -> [bool; 3] {
	assert_eq!(
		keep(sandbox, path.to_path_buf(), access),
		RecordEnd::Kept,
		"{path:?}"
	);
	let stays_passed = || sandbox.outcome() == PASSED;
	let at_first = stays_passed();
	sandbox.write("b.txt", "2");
	let after_an_edit = stays_passed();
	sandbox.git(&["add", "."]);
	sandbox.git(&["commit", "--quiet", "--message", "b"]);
	[at_first, after_an_edit, stays_passed()]
}

fn with_git_folder_elsewhere() -> Sandbox {
	let mut sandbox = Sandbox::new(SETTING, &[("a.txt", "a")]);
	sandbox.option.full = true;
	let store = sandbox.path("store");
	sandbox.git(&[
		"init",
		"--quiet",
		"--separate-git-dir",
		store.to_str().unwrap(),
	]);
	sandbox
}

#[test]
fn name_git_does_not_know_is_no_state_of_the_repository() {
	for name in ["conda-meta/history", "pyvenv.cfg"] {
		let mut sandbox = Sandbox::new(SETTING, &[("a.txt", "a")]);
		sandbox.option.full = true;
		let path = sandbox.root.join(".git").join(name);
		assert_eq!(
			outcome_after_each_change(&sandbox, &path, Access::Absent),
			[true, true, true],
			"{name}"
		);
	}
}

#[test]
fn git_folder_the_user_takes_away_never_counts() {
	for (name, access) in [(".git/HEAD", Access::Read), (".git", Access::List)] {
		let setting = "[check.a]\ncommand = [\"tool\"]\ninput = [\"!.git\"]\n";
		let mut sandbox = Sandbox::new(setting, &[("a.txt", "a")]);
		sandbox.option.full = true;
		assert_eq!(
			outcome_after_each_change(&sandbox, &sandbox.root.join(name), access),
			[true, true, true],
			"{name}"
		);
	}
}

#[test]
fn each_part_of_the_repository_counts_for_itself() {
	for (name, access, holds_after_a_commit) in [
		("", Access::List, true),
		("MERGE_HEAD", Access::Stat, true),
		("config", Access::Read, true),
		("index", Access::Read, false),
		("logs/HEAD", Access::Read, false),
		("refs/heads", Access::List, true),
		("refs/heads/main", Access::Read, true),
		("refs/heads/topic", Access::Read, false),
	] {
		let sandbox = with_git_folder_elsewhere();
		let path = sandbox.path("store").join(name);
		assert_eq!(
			outcome_after_each_change(&sandbox, &path, access),
			[true, true, holds_after_a_commit],
			"{name}"
		);
	}
}

#[test]
fn place_of_the_repository_holds_after_an_edit_and_a_commit() {
	for (name, access) in [
		("", Access::Stat),
		("commondir", Access::Read),
		("info/exclude", Access::Read),
	] {
		let sandbox = with_git_folder_elsewhere();
		let path = sandbox.path("store").join(name);
		assert_eq!(
			outcome_after_each_change(&sandbox, &path, access),
			[true; 3],
			"{name}"
		);
	}
	let linked = with_git_folder_elsewhere().in_worktree("linked");
	let path = linked.root.join(".git");
	assert_eq!(
		outcome_after_each_change(&linked, &path, Access::Read),
		[true; 3]
	);
}

#[test]
fn state_seen_through_a_link_is_the_state_of_the_repository() {
	let through = Sandbox::new(SETTING, &[]);
	symlink(".git", through.root.join("way")).unwrap();
	let index = through.root.join("way/index");
	assert_eq!(
		outcome_after_each_change(&through, &index, Access::Read),
		[true, true, false]
	);

	let mut moved = Sandbox::new(SETTING, &[]);
	moved.option.full = true;
	let store = moved.path("store");
	fs::rename(moved.root.join(".git"), &store).unwrap();
	symlink(&store, moved.root.join(".git")).unwrap();
	assert_eq!(
		outcome_after_each_change(&moved, &store.join("index"), Access::Read),
		[true, true, false]
	);
}

#[test]
fn worktree_inside_the_git_folder_is_no_state_of_it() {
	let sandbox = with_git_folder_elsewhere().in_worktree("store/inner");
	let file = sandbox.root.join("a.txt");
	assert_eq!(
		outcome_after_each_change(&sandbox, &file, Access::Read),
		[true; 3]
	);
	fs::write(file, "2").unwrap();
	assert_ne!(sandbox.outcome(), PASSED);
}

#[test]
fn staged_state_counts_with_the_state_of_the_repository() {
	let sandbox = with_git_folder_elsewhere();
	sandbox.write("b.txt", "2");
	let index = sandbox.path("store/index");
	assert_eq!(keep(&sandbox, index, Access::Read), RecordEnd::Kept);
	assert_eq!(sandbox.outcome(), PASSED);
	sandbox.git(&["add", "b.txt"]);
	assert_ne!(sandbox.outcome(), PASSED);
}

fn is_stale_after(root: &str, name: &str, change_list: &[&[&str]]) -> bool {
	let mut sandbox = Sandbox::new_below(root, SETTING, &[("a.txt", "a")]);
	sandbox.option.full = true;
	sandbox.git(&["branch", "index"]);
	sandbox.git(&["branch", "a/objects/b"]);
	sandbox.git(&["config", "my.key", "0"]);
	sandbox.git(&["commit", "--quiet", "--allow-empty", "--message", "second"]);
	let path = sandbox.root.join(".git").join(name);
	let access = if path.is_dir() {
		Access::List
	} else {
		Access::Read
	};
	assert_eq!(keep(&sandbox, path, access), RecordEnd::Kept, "{name}");
	assert_eq!(sandbox.outcome(), PASSED, "{name}");
	for change in change_list {
		sandbox.git(change);
	}
	sandbox.outcome() != PASSED
}

#[test]
fn each_name_of_the_repository_counts_wherever_the_project_lies() {
	for root in ["work", "objects/work"] {
		for (name, change) in [
			("config", ["config", "my.key", "1"].as_slice()),
			("refs/heads/a/objects/b", &["branch", "-f", "a/objects/b"]),
			("refs/heads/index", &["branch", "-f", "index"]),
			("refs/tags", &["tag", "v1"]),
		] {
			assert!(is_stale_after(root, name, &[change]), "{root} {name}");
		}
		assert!(!is_stale_after(root, "objects", &[&["status"]]), "{root}");
	}
}

#[test]
fn flag_of_an_index_entry_counts() {
	for flag in ["--assume-unchanged", "--skip-worktree"] {
		assert!(
			is_stale_after("work", "index", &[&["update-index", flag, "a.txt"]]),
			"{flag}"
		);
	}
	assert!(!is_stale_after("work", "index", &[&["status"]]));
}

#[test]
fn index_of_another_repository_counts_by_its_content() {
	let mut sandbox = Sandbox::new(SETTING, &[("a.txt", "a")]);
	sandbox.option.full = true;
	let other = sandbox.root.join(".git/modules/sub/index");
	fs::create_dir_all(other.parent().unwrap()).unwrap();
	fs::write(&other, "1").unwrap();
	assert_eq!(keep(&sandbox, other.clone(), Access::Read), RecordEnd::Kept);
	assert_eq!(sandbox.outcome(), PASSED);
	fs::write(&other, "2").unwrap();
	assert_ne!(sandbox.outcome(), PASSED);
}
