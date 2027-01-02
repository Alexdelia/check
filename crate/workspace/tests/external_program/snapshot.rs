use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use workspace::CopyRequest;

use crate::sandbox::{PLAIN, Sandbox, staged, worktree};

fn ignored<const COUNT: usize>(ignored_list: [PathBuf; COUNT]) -> CopyRequest {
	CopyRequest {
		ignored_list: ignored_list.into(),
		..CopyRequest::default()
	}
}

#[test]
fn snapshot_holds_the_target_and_the_ignored_files_that_were_asked() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write(".gitignore", "*.env\nfolder\n");
	sandbox.write("a.txt", "staged");
	sandbox.run(&["add", "--all"]);
	sandbox.write("a.txt", "disk");
	sandbox.write("dx/tool.env", "tool");
	sandbox.write("folder/b", "b");
	fs::set_permissions(
		sandbox.root.join("dx/tool.env"),
		Permissions::from_mode(0o755),
	)
	.unwrap();
	fs::write(sandbox.path("outside.env"), "outside").unwrap();

	let snapshot = sandbox
		.ready(&staged())
		.snapshot(&ignored([
			"./dx/tool.env".into(),
			"gone.env".into(),
			"check.toml/below".into(),
			"../outside.env".into(),
			sandbox.path("outside.env"),
			"folder".into(),
			"a.txt".into(),
		]))
		.unwrap()
		.unwrap();

	let read = |name: &str| fs::read_to_string(snapshot.root().join(name)).ok();
	assert_eq!(read("a.txt").as_deref(), Some("staged"));
	assert_eq!(read("dx/tool.env").as_deref(), Some("tool"));
	assert_eq!(read("folder/b"), None);
	let mode = fs::metadata(snapshot.root().join("dx/tool.env"))
		.unwrap()
		.permissions()
		.mode();
	assert_eq!(mode & 0o111, 0o111);
	assert_eq!(
		fs::read_to_string(sandbox.root.join("a.txt")).unwrap(),
		"disk"
	);
}

#[test]
fn worktree_has_no_snapshot() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);

	let error = sandbox
		.ready(&worktree())
		.snapshot(&CopyRequest::default())
		.unwrap_err();

	assert!(error.to_string().contains("not of the worktree"), "{error}");
}

#[test]
fn two_snapshots_at_the_same_time_are_two_folders_and_one_after_the_other_is_one() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	let workspace = sandbox.ready(&staged());

	let snapshot = || {
		workspace
			.snapshot(&CopyRequest::default())
			.unwrap()
			.unwrap()
	};

	let first = snapshot();
	let second = snapshot();
	let first_root = first.root().to_path_buf();
	assert_ne!(first_root, second.root());
	drop(first);

	assert_eq!(snapshot().root(), first_root);
}

#[test]
fn five_wanting_a_snapshot_at_once_get_four_folders_and_nothing() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	let workspace = &sandbox.ready(&staged());

	let (sender, receiver) = mpsc::channel();
	thread::scope(|scope| {
		for _ in 0_i32..5_i32 {
			let own_sender = sender.clone();
			drop(scope.spawn(move || {
				own_sender
					.send(workspace.snapshot(&CopyRequest::default()).unwrap())
					.unwrap();
			}));
		}
	});
	drop(sender);
	let found_list: Vec<_> = receiver.iter().collect();
	let root_set: BTreeSet<PathBuf> = found_list
		.iter()
		.flatten()
		.map(|snapshot| snapshot.root().to_path_buf())
		.collect();

	assert_eq!(root_set.len(), 4);
	assert_eq!(found_list.iter().flatten().count(), 4);
	drop(found_list);
	let next = workspace
		.snapshot(&CopyRequest::default())
		.unwrap()
		.unwrap();
	assert!(next.root().join("check.toml").exists());
	assert!(root_set.contains(next.root()));
}

#[test]
fn ignored_file_of_an_earlier_snapshot_is_gone() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write(".gitignore", "*.env\n");
	sandbox.commit("first");
	sandbox.write("dx/tool.env", "tool");
	let workspace = sandbox.ready(&staged());
	let placed = workspace
		.snapshot(&ignored(["dx/tool.env".into()]))
		.unwrap()
		.unwrap();
	let place = placed.root().join("dx/tool.env");
	assert!(place.exists());
	drop(placed);

	let next = workspace
		.snapshot(&CopyRequest::default())
		.unwrap()
		.unwrap();

	assert!(!place.exists());
	assert!(place.starts_with(next.root()));
}

#[test]
fn snapshot_that_is_filled_again_holds_the_target_and_the_ignored_files_of_now() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write(".gitignore", "*.env\n");
	sandbox.write("a.txt", "a");
	sandbox.commit("first");
	sandbox.write("tool.env", "old");
	let workspace = sandbox.ready(&staged());
	let request = ignored([PathBuf::from("tool.env")]);
	let snapshot = workspace.snapshot(&request).unwrap().unwrap();
	let place = |name: &str| snapshot.root().join(name);
	fs::write(place("a.txt"), "changed").unwrap();
	fs::write(place("made.txt"), "made").unwrap();
	fs::remove_file(place("check.toml")).unwrap();
	sandbox.write("tool.env", "new");

	workspace.refill(&snapshot, &request).unwrap();

	let read = |name: &str| fs::read_to_string(place(name)).ok();
	assert_eq!(read("a.txt").as_deref(), Some("a"));
	assert_eq!(read("made.txt"), None);
	assert!(read("check.toml").is_some());
	assert_eq!(read("tool.env").as_deref(), Some("new"));
}

#[test]
fn shell_waits_for_any_copy_of_the_files_and_says_so() {
	let sandbox = Sandbox::with_shell("export MARK=one");
	let workspace = sandbox.ready(&staged());
	for _ in 0_i32..4_i32 {
		sandbox.held_list.borrow_mut().push(
			workspace
				.snapshot(&CopyRequest::default())
				.unwrap()
				.unwrap(),
		);
	}
	sandbox.write("flake.nix", "staged");
	sandbox.run(&["add", "flake.nix"]);
	sandbox.write("flake.nix", "disk");

	drop(sandbox.ready(&staged()));

	assert_eq!(sandbox.held_list.borrow().len(), 3);
	assert!(
		sandbox
			.notice_list
			.borrow()
			.iter()
			.any(|text| text == "waiting for a free copy of the files, other runs use them all")
	);
}
