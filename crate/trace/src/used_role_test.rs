use std::fs;
use std::path::PathBuf;

use crate::test_support::Sandbox;
use crate::{Access, RecordedInput, Role};

fn text(recorded: &RecordedInput) -> String {
	serde_json::to_string(recorded).unwrap()
}

#[test]
fn file_of_the_target_folder_follows_the_folder() {
	let mut sandbox = Sandbox::new();
	sandbox.write("../target/debug/a", "1");
	sandbox.set_role("../target/debug/a", Role::Target(PathBuf::from("debug/a")));
	let recorded = sandbox.record(&[(&sandbox.outside("target/debug/a"), Access::Read)]);
	assert_eq!(sandbox.difference(&recorded), None);
	assert!(text(&recorded).contains(r#""target":{"read":{"debug/":{"a""#));
	sandbox.write("debug/a", "1");
	sandbox.write("../target/debug/a", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("debug/a"));
}

#[test]
fn program_is_the_path_its_name_leads_to_and_its_content() {
	let mut sandbox = Sandbox::new();
	for folder in ["one", "two"] {
		sandbox.write(&format!("{folder}/tool"), "same");
		sandbox.mode(&format!("{folder}/tool"), 0o755);
	}
	for name in ["none/tool", "one/tool"] {
		sandbox.set_role(name, Role::Program("tool".into()));
	}
	sandbox.resolve("tool", "one/tool");
	let recorded = sandbox.record(&[("none/tool", Access::Absent), ("one/tool", Access::Read)]);
	assert_eq!(sandbox.stored_list(&recorded), []);
	assert_eq!(sandbox.difference(&recorded), None);

	sandbox.resolve("tool", "two/tool");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("tool"));
	sandbox.resolve("tool", "one/tool");
	sandbox.write("one/tool", "other");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("tool"));
	sandbox.remove("one/tool");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("tool"));
}

#[test]
fn program_nobody_found_must_stay_unknown() {
	let mut sandbox = Sandbox::new();
	sandbox.set_role("bin/tool", Role::Program("tool".into()));
	let recorded = sandbox.record(&[("bin/tool", Access::Absent)]);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("bin/tool", "");
	sandbox.resolve("tool", "bin/tool");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("tool"));
}

#[test]
fn program_behind_a_link_is_also_where_the_link_leads() {
	let mut sandbox = Sandbox::new();
	for folder in ["one", "two"] {
		sandbox.write(&format!("{folder}/tool"), "same");
	}
	sandbox.folder("bin");
	sandbox.link("../one/tool", "bin/tool");
	sandbox.set_role("bin/tool", Role::Program("tool".into()));
	sandbox.resolve("tool", "bin/tool");
	let recorded = sandbox.record(&[("bin/tool", Access::Read)]);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.link("../two/tool", "bin/tool");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("bin/tool"));
}

#[test]
fn state_of_the_repository_stands_for_every_file_of_git() {
	let mut sandbox = Sandbox::new();
	sandbox.write(".git/index", "1");
	for name in [".git/index", ".git/MERGE_HEAD"] {
		sandbox.set_role(name, Role::Repository);
	}
	sandbox.set_repository("clean");
	for (name, access) in [
		(".git/index", Access::Read),
		(".git/MERGE_HEAD", Access::Absent),
	] {
		let recorded = sandbox.record(&[(name, access)]);
		sandbox.write(".git/index", "2");
		assert_eq!(sandbox.difference(&recorded), None);
		sandbox.set_repository("dirty");
		assert_eq!(sandbox.difference(&recorded).as_deref(), Some(name));
		sandbox.set_repository("clean");
	}
}

#[test]
fn name_of_the_repository_is_left_out_of_a_listing() {
	let mut sandbox = Sandbox::new();
	sandbox.folder(".git");
	sandbox.set_role(".git", Role::Repository);
	let recorded = sandbox.record(&[("", Access::List)]);
	fs::remove_dir(sandbox.path(".git")).unwrap();
	sandbox.write(".git", "gitdir: elsewhere");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("new", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some(""));
}

#[test]
fn state_of_a_tool_counts_only_when_it_was_only_read() {
	let mut sandbox = Sandbox::new();
	for name in ["cache", "cache/state"] {
		sandbox.set_role(name, Role::OwnWriteNever(PathBuf::from(name)));
	}
	sandbox.write("cache/state", "1");
	let input_list = [("cache", Access::List), ("cache/state", Access::Read)];
	let recorded = sandbox.record_with_output(&input_list, &["cache/state"]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[("cache".to_owned(), Access::List)]
	);
	sandbox.write("cache/state", "2");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("cache/foreign", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("cache"));
	sandbox.remove("cache/foreign");
	sandbox.write("cache/state", "1");

	let only_read = sandbox.record(&input_list);
	assert_eq!(sandbox.difference(&only_read), None);
	sandbox.write("cache/state", "2");
	assert_eq!(
		sandbox.difference(&only_read).as_deref(),
		Some("cache/state")
	);
	sandbox.write("cache/state", "1");
	sandbox.write("cache/new", "");
	assert_eq!(sandbox.difference(&only_read).as_deref(), Some("cache"));
}

#[test]
fn file_of_the_worktree_counts_in_a_snapshot_as_the_file_it_equals() {
	let mut sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.write("../worktree/a", "1");
	sandbox.folder("../worktree/folder");
	for name in ["a", "folder", "none"] {
		let role = Role::Foreign(PathBuf::from(name));
		sandbox.set_role(&format!("../worktree/{name}"), role);
	}
	let [file, folder, none] =
		["a", "folder", "none"].map(|name| sandbox.outside(&format!("worktree/{name}")));
	for access in [Access::Read, Access::Stat] {
		let recorded = sandbox.record(&[
			(&file, access),
			(&folder, Access::Stat),
			(&none, Access::Absent),
		]);
		assert_eq!(
			sandbox.stored_list(&recorded),
			[
				("a".to_owned(), access),
				("TOP/worktree/folder".to_owned(), Access::Stat),
				("TOP/worktree/none".to_owned(), Access::Absent),
			]
		);
		let (tree, _) = recorded.split();
		assert_eq!(sandbox.stored_list(&tree), [("a".to_owned(), access)]);
		sandbox.write("../worktree/a", "2");
		assert_eq!(sandbox.difference(&tree), None);
		let error = sandbox.try_record(&[(&file, access)], &[]).unwrap_err();
		assert_eq!(
			error.to_string(),
			"used a of the worktree, not of the commit"
		);
		sandbox.write("../worktree/a", "1");
	}
	sandbox.mode("../worktree/a", 0o755);
	drop(
		sandbox
			.try_record(&[(&file, Access::Read)], &[])
			.unwrap_err(),
	);
}

#[test]
fn tool_state_by_name_is_nothing_and_no_name_in_a_listing() {
	let sandbox = Sandbox::new().ignore("__pycache__");
	sandbox.write("a", "1");
	let recorded = sandbox.record(&[("", Access::List), ("__pycache__/a.pyc", Access::Absent)]);
	sandbox.write("__pycache__/a.pyc", "1");
	assert_eq!(sandbox.difference(&recorded), None);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[(String::new(), Access::List)]
	);
}
