use std::fs;
use std::os::unix::fs::symlink;

use workspace::{CopyRequest, Target};

use crate::sandbox::{PLAIN, Sandbox, staged, targeted};

#[test]
fn link_into_the_repository_leads_to_the_snapshot() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("dx/rc", "staged");
	sandbox.write("a/plain", "");
	for (link, target) in [
		("absolute", sandbox.root.join("dx/rc")),
		("a/deep", sandbox.root.join("dx")),
		("around", "../work/dx/rc".into()),
		("inside", "dx/rc".into()),
		("outside", sandbox.path("outside")),
	] {
		symlink(target, sandbox.root.join(link)).unwrap();
	}
	fs::write(sandbox.path("outside"), "outside").unwrap();
	sandbox.commit("first");
	sandbox.write("dx/rc", "disk");
	let workspace = sandbox.ready(&staged());

	for _ in 0..2_u8 {
		let snapshot = workspace
			.snapshot(&CopyRequest::default())
			.unwrap()
			.unwrap();
		let read = |name: &str| fs::read_to_string(snapshot.root().join(name)).unwrap();
		for name in ["absolute", "a/deep/rc", "around", "inside"] {
			assert_eq!(read(name), "staged", "{name}");
		}
		assert_eq!(read("outside"), "outside");
	}
	assert!(
		sandbox
			.root
			.join("absolute")
			.read_link()
			.unwrap()
			.is_absolute()
	);
}

#[test]
fn link_to_what_git_ignores_is_left_alone() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write(".gitignore", ".store/\n");
	sandbox.write(".store/x", "ignored");
	sandbox.write("venv/.gitignore", "*\n");
	sandbox.write("venv/x", "ignored");
	for (link, target) in [
		("alias", ".store".into()),
		("folder", sandbox.root.join(".store")),
		("file", sandbox.root.join(".store/x")),
		("own", sandbox.root.join("venv")),
		("through", sandbox.root.join("alias")),
	] {
		symlink(target, sandbox.root.join(link)).unwrap();
	}
	sandbox.commit("first");

	let snapshot = sandbox
		.ready(&staged())
		.snapshot(&CopyRequest::default())
		.unwrap()
		.unwrap();

	for name in ["folder/x", "file", "own/x", "through/x"] {
		let read = fs::read_to_string(snapshot.root().join(name));
		assert_eq!(read.ok().as_deref(), Some("ignored"), "{name}");
	}
}

#[test]
fn link_to_a_file_the_commit_lacks_leads_nowhere() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("real/x", "forgotten");
	for (link, target) in [("folder", "real"), ("file", "real/x")] {
		symlink(sandbox.root.join(target), sandbox.root.join(link)).unwrap();
	}
	sandbox.run(&["add", "check.toml", "folder", "file"]);
	sandbox.run(&["commit", "--quiet", "--message", "first"]);

	for request in [staged(), targeted(Target::Commit("HEAD".to_owned()))] {
		let snapshot = sandbox
			.ready(&request)
			.snapshot(&CopyRequest::default())
			.unwrap()
			.unwrap();
		for name in ["folder/x", "file"] {
			assert!(!snapshot.root().join(name).exists(), "{name}");
		}
		drop(snapshot);
		sandbox.run(&["add", "real"]);
	}
}
