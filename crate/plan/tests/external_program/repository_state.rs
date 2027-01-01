use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use jiff::Timestamp;
use plan::{RecordEnd, RecordedOutcome, RecordedRun};
use trace::{Access, Trace};
use workspace::Target;

use crate::sandbox::Sandbox;

const LATER: Timestamp = Timestamp::constant(4_000_000_000, 0);
const PASSED: [&str; 1] = ["a passed 1 run []"];
const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\ninput = \"recorded\"\n";

fn is_kept(sandbox: &Sandbox, path: PathBuf, wanted: Access) -> bool {
	let access = if path.exists() {
		wanted
	} else {
		Access::Absent
	};
	let workspace = sandbox.workspace(Target::Worktree);
	let plan = sandbox.plan_of(&workspace);
	let end = plan.check_list[0]
		.keep_recorded(&RecordedRun {
			counts_whole_tree: false,
			now: LATER,
			outcome: RecordedOutcome::Passed,
			run_folder_list: &[],
			started: LATER,
			store: &sandbox.store,
			trace: &Trace {
				access_map: BTreeMap::from([(path, access)]),
				..Trace::default()
			},
			view: &workspace.view(),
		})
		.unwrap();
	end == RecordEnd::Kept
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
fn state_in_a_git_folder_of_another_name_is_never_stored() {
	let sandbox = with_git_folder_elsewhere();
	for (name, access) in [
		("", Access::List),
		("MERGE_HEAD", Access::Stat),
		("config", Access::Read),
		("index", Access::Read),
		("info/exclude", Access::List),
		("refs/heads", Access::List),
		("refs/heads", Access::Stat),
		("refs/heads/main", Access::Read),
	] {
		let path = sandbox.path("store").join(name);
		assert!(!is_kept(&sandbox, path, access), "{name} {access:?}");
	}
	for (name, access) in [
		("", Access::Stat),
		("commondir", Access::Read),
		("info/exclude", Access::Read),
	] {
		let path = sandbox.path("store").join(name);
		assert!(is_kept(&sandbox, path, access), "{name} {access:?}");
	}
}

#[test]
fn state_seen_through_a_link_to_the_git_folder_is_never_stored() {
	let sandbox = Sandbox::new(SETTING, &[]);
	symlink(".git", sandbox.root.join("way")).unwrap();
	for name in ["MERGE_HEAD", "index"] {
		let path = sandbox.root.join("way").join(name);
		assert!(!is_kept(&sandbox, path, Access::Read), "{name}");
	}
	assert!(is_kept(&sandbox, sandbox.root.join("way"), Access::Stat));
}

#[test]
fn state_behind_a_git_folder_that_is_a_link_is_never_stored() {
	let sandbox = Sandbox::new(SETTING, &[]);
	let store = sandbox.path("store");
	fs::rename(sandbox.root.join(".git"), &store).unwrap();
	symlink(&store, sandbox.root.join(".git")).unwrap();
	for name in ["MERGE_HEAD", "index"] {
		assert!(!is_kept(&sandbox, store.join(name), Access::Read), "{name}");
	}
	assert!(is_kept(&sandbox, store, Access::Stat));
}

#[test]
fn worktree_inside_the_git_folder_is_no_state_of_it() {
	let sandbox = with_git_folder_elsewhere().in_worktree("store/inner");
	for name in ["config", "worktrees/inner/HEAD"] {
		let path = sandbox.path("store").join(name);
		assert!(!is_kept(&sandbox, path, Access::Read), "{name}");
	}
	assert!(is_kept(&sandbox, sandbox.root.join("a.txt"), Access::Read));
	assert_eq!(sandbox.outcome(), PASSED);
	fs::write(sandbox.root.join("a.txt"), "2").unwrap();
	assert_ne!(sandbox.outcome(), PASSED);
}
