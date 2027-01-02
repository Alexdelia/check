use std::fs;
use std::path::{Path, PathBuf};

use workspace::{BaseRule, CopyRequest, OpenErrorKind, OpenRequest, ShellState, Target};

use crate::sandbox::{PLAIN, Sandbox, based, name_list, staged, targeted, worktree};

#[test]
fn project_opens_from_a_folder_below_its_root() {
	let mut sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("a/b/c.txt", "c");
	sandbox.write("a/check.toml", "[check.wrong]\ncommand = [\"true\"]\n");
	sandbox.commit("first");
	sandbox.caller.directory = sandbox.root.join("a/b");

	let workspace = sandbox.ready(&worktree());

	assert_eq!(workspace.root, sandbox.root);
	assert_eq!(name_list(&workspace), ["a"]);
	assert!(workspace.is_default_branch);
	assert!(workspace.is_worktree());
	assert_eq!(workspace.shell, ShellState::None);
	assert_eq!(workspace.tree_id, None);
	assert_eq!(
		workspace.warning_list,
		[
			"a/check.toml is not read: check --config a/check.toml, or extend = [\"a/check.toml\"] in check.toml"
		]
	);
	assert_eq!(workspace.disk().unwrap(), workspace.listing);
}

#[test]
fn untracked_file_is_listed_and_an_ignored_one_is_not() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write(".gitignore", "*.log\n");
	sandbox.commit("first");
	sandbox.write("new.txt", "new");
	sandbox.write("a.log", "log");

	let workspace = sandbox.ready(&worktree());

	assert!(
		workspace
			.listing
			.untracked_set
			.contains(Path::new("new.txt"))
	);
	assert!(!workspace.listing.tree.contains(Path::new("a.log")));
	assert_eq!(
		workspace.view().read(Path::new("a.log")).unwrap().unwrap(),
		b"log"
	);
}

#[test]
fn linked_worktree_has_its_own_root_and_the_same_repository_folder() {
	let mut sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	let main = sandbox.ready(&worktree());
	let linked = sandbox.path("linked");
	sandbox.run(&["worktree", "add", "-b", "side", linked.to_str().unwrap()]);
	sandbox.caller.directory.clone_from(&linked);

	let workspace = sandbox.ready(&worktree());

	assert_eq!(workspace.root, linked);
	assert_eq!(workspace.repository, main.repository);
	assert!(!workspace.is_default_branch);
	assert_eq!(workspace.base.unwrap().name, "main");
}

#[test]
fn repository_without_a_worktree_is_refused() {
	let mut sandbox = Sandbox::new();
	sandbox.run(&[
		"init",
		"--quiet",
		"--bare",
		sandbox.path("bare").to_str().unwrap(),
	]);
	for directory in [sandbox.path("bare"), sandbox.root.join(".git")] {
		sandbox.caller.directory = directory;

		let error = sandbox.error(&worktree());

		assert_eq!(error.kind, OpenErrorKind::Usage);
		assert_eq!(error.message, "no worktree here");
		assert_eq!(error.help.as_deref(), Some("run check in a checkout"));
	}
}

#[test]
fn repository_without_a_commit_is_read_from_the_disk_and_from_the_index() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("b.txt", "b");
	sandbox.run(&["add", "check.toml"]);

	let workspace = sandbox.ready(&worktree());
	assert_eq!(workspace.head, None);
	assert!(workspace.base.is_none());
	assert!(workspace.is_default_branch);
	assert_eq!(workspace.warning_list, [""; 0]);
	assert_eq!(workspace.listing.tree.len(), 2);

	let index = sandbox.ready(&OpenRequest {
		base: BaseRule::Head,
		target: Target::Index(None),
		..OpenRequest::default()
	});
	assert!(index.base.is_none());
	assert_eq!(index.listing.tree.len(), 1);
	let snapshot = index.snapshot(&CopyRequest::default()).unwrap().unwrap();
	assert!(snapshot.root().join("check.toml").exists());
}

#[test]
fn detached_head_is_on_no_branch() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	sandbox.run(&["checkout", "--quiet", "--detach"]);
	sandbox.commit("second");

	let workspace = sandbox.ready(&worktree());

	assert!(!workspace.is_default_branch);
	assert_eq!(workspace.base.unwrap().name, "main");
}

#[test]
fn index_file_of_a_hook_is_the_one_that_is_read() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	let index = fs::read(sandbox.root.join(".git/index")).unwrap();
	fs::write(sandbox.root.join(".git/next-index-1"), index).unwrap();
	sandbox.run(&["rm", "--quiet", "--cached", "check.toml"]);

	let hook = targeted(Target::Index(Some(PathBuf::from(".git/next-index-1"))));

	assert_eq!(name_list(&sandbox.ready(&hook)), ["a"]);
	assert_eq!(sandbox.error(&staged()).kind, OpenErrorKind::Setting);
}

#[test]
fn conflict_in_the_index_names_the_file() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("a.txt", "first");
	sandbox.commit("first");
	sandbox.run(&["checkout", "--quiet", "-b", "side"]);
	sandbox.write("a.txt", "side");
	sandbox.commit("side");
	sandbox.run(&["checkout", "--quiet", "main"]);
	sandbox.write("a.txt", "main");
	sandbox.commit("main");
	assert!(!sandbox.git_try(&sandbox.root, &["merge", "side"]).passed());

	let error = sandbox.error(&staged());

	assert_eq!(error.kind, OpenErrorKind::Usage);
	assert_eq!(error.message, "`a.txt` is not merged");
	assert_eq!(error.path.as_deref(), Some(Path::new("a.txt")));
	assert_eq!(name_list(&sandbox.ready(&worktree())), ["a"]);
}

#[test]
fn commit_is_judged_with_its_own_setting() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	sandbox.run(&["checkout", "--quiet", "-b", "side"]);
	sandbox.write("check.toml", "[check.second]\ncommand = [\"true\"]\n");
	sandbox.commit("second");
	sandbox.write("check.toml", "broken");

	let workspace = sandbox.ready(&targeted(Target::Commit("side".to_owned())));

	assert_eq!(name_list(&workspace), ["second"]);
	assert!(!workspace.is_default_branch);
	assert_eq!(workspace.base.as_ref().unwrap().name, "main");
	assert_eq!(
		workspace.head.unwrap().to_string(),
		sandbox.git(&["rev-parse", "side"])
	);
	assert_eq!(
		workspace.tree_id.unwrap().to_string(),
		sandbox.git(&["rev-parse", "side^{tree}"])
	);
}

#[test]
fn unknown_revision_is_a_usage_error() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	for name in [
		"gone",
		"",
		"--all",
		"a..b",
		"HEAD:check.toml",
		"@{upstream}",
		"x\ny",
	] {
		for request in [
			targeted(Target::Commit(name.to_owned())),
			based(BaseRule::Revision(name.to_owned())),
		] {
			let error = sandbox.error(&request);

			assert_eq!(error.kind, OpenErrorKind::Usage, "{name}");
			assert_eq!(error.message, format!("unknown revision '{name}'"));
		}
	}
}

#[test]
fn folder_without_git_is_read_whole() {
	let mut sandbox = Sandbox::without_git();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("a/b.txt", "b");
	sandbox.caller.directory = sandbox.root.join("a");

	let workspace = sandbox.ready(&worktree());

	assert_eq!(workspace.root, sandbox.root);
	assert!(workspace.git.is_none());
	assert!(workspace.base.is_none());
	assert_eq!(workspace.listing.tree.len(), 2);
	assert_eq!(workspace.warning_list, [""; 0]);
	assert_eq!(workspace.disk().unwrap(), workspace.listing);
	assert_eq!(sandbox.error(&staged()).message, "no git repository here");
}
