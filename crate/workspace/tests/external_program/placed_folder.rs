use std::fs;
use std::os::unix::fs::{MetadataExt as _, symlink};
use std::path::{Path, PathBuf};

use tree::Snapshot;
use workspace::CopyRequest;

use crate::sandbox::{PLAIN, Sandbox, staged};

fn copied(sandbox: &Sandbox, environment_list: &[&Path]) -> Snapshot {
	sandbox
		.ready(&staged())
		.snapshot(&CopyRequest {
			environment_list: environment_list
				.iter()
				.map(|path| path.to_path_buf())
				.collect(),
			..CopyRequest::default()
		})
		.unwrap()
		.unwrap()
}

fn environment(sandbox: &Sandbox, folder: &Path) {
	for name in ["bin", "lib/python3.13/site-packages"] {
		fs::create_dir_all(folder.join(name)).unwrap();
	}
	fs::write(folder.join("pyvenv.cfg"), "version = 3.13\n").unwrap();
	fs::write(folder.join("bin/python"), "").unwrap();
	symlink("lib", folder.join("lib64")).unwrap();
	assert!(folder.starts_with(sandbox.path("")));
}

fn status(sandbox: &Sandbox, snapshot: &Snapshot) -> String {
	sandbox.git_in(snapshot.root(), &["status", "--porcelain"])
}

#[test]
fn environment_is_a_folder_of_links_git_does_not_see() {
	for ignore in [".venv/\n", ".venv\n", ""] {
		let sandbox = Sandbox::new();
		let folder = sandbox.root.join(".venv");
		sandbox.write("check.toml", PLAIN);
		sandbox.write(".gitignore", ignore);
		sandbox.commit("first");
		environment(&sandbox, &folder);
		if ignore.is_empty() {
			fs::write(folder.join(".gitignore"), "*\n").unwrap();
		}
		let snapshot = copied(&sandbox, &[&folder]);
		let copy = snapshot.root().join(".venv");
		assert!(!copy.is_symlink() && copy.is_dir());
		assert!(!copy.join("pyvenv.cfg").is_symlink());
		assert_eq!(fs::read_link(copy.join("bin")).unwrap(), folder.join("bin"));
		assert_eq!(fs::read_link(copy.join("lib64")).unwrap(), Path::new("lib"));
		assert_eq!(status(&sandbox, &snapshot), "", "{ignore:?}");
		fs::remove_file(copy.join("pyvenv.cfg")).unwrap();
		drop(snapshot);
		drop(copied(&sandbox, &[]));
		assert!(!copy.exists());
		for name in ["pyvenv.cfg", "bin/python", "lib64"] {
			assert!(folder.join(name).exists(), "{name}");
		}
	}
}

#[test]
fn environment_that_is_a_link_or_lies_below_a_folder_is_placed_too() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("app/main.py", "");
	sandbox.write(".gitignore", ".venv\n");
	sandbox.commit("first");
	let far = sandbox.path("far");
	environment(&sandbox, &far);
	symlink(&far, sandbox.root.join("app/.venv")).unwrap();
	let snapshot = copied(&sandbox, &[&sandbox.root.join("app/.venv"), &far]);
	let copy = snapshot.root().join("app/.venv");
	assert!(!copy.is_symlink());
	assert_eq!(fs::read_link(copy.join("bin")).unwrap(), far.join("bin"));
	assert_eq!(status(&sandbox, &snapshot), "");
}

#[test]
fn folder_behind_a_link_of_the_tree_is_left_alone() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	let far = sandbox.path("far");
	fs::create_dir_all(&far).unwrap();
	symlink(&far, sandbox.root.join("app")).unwrap();
	sandbox.commit("first");
	environment(&sandbox, &far.join(".venv"));
	fs::remove_file(far.join(".venv/pyvenv.cfg")).unwrap();
	let snapshot = copied(&sandbox, &[&sandbox.root.join("app/.venv")]);
	assert!(snapshot.root().join("app").is_symlink());
	assert!(!far.join(".venv/.gitignore").exists());
}

#[test]
fn state_of_dart_is_a_copy_that_is_renewed() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write(".gitignore", ".dart_tool/\n");
	sandbox.write("app/pubspec.yaml", "");
	sandbox.commit("first");
	let name = "app/.dart_tool/package_config.json";
	for text in ["one", "two"] {
		sandbox.write(name, text);
		let snapshot = copied(&sandbox, &[]);
		let copy = snapshot.root().join(name);
		assert_eq!(fs::read_to_string(&copy).unwrap(), text);
		fs::write(copy, "tool").unwrap();
		assert_eq!(fs::read_to_string(sandbox.root.join(name)).unwrap(), text);
	}
	fs::remove_file(sandbox.root.join(name)).unwrap();
	assert!(!copied(&sandbox, &[]).root().join(name).exists());
}

#[test]
fn what_lies_beside_the_repository_lies_beside_the_copy() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	fs::write(sandbox.path("typos.toml"), "1").unwrap();
	fs::create_dir_all(sandbox.path("deny")).unwrap();
	let request = CopyRequest {
		neighbor_list: [
			"../typos.toml",
			"a/../../deny/rule.toml",
			"../gone",
			"..",
			"a",
		]
		.map(PathBuf::from)
		.into(),
		..CopyRequest::default()
	};
	let workspace = sandbox.ready(&staged());
	let snapshot = workspace.snapshot(&request).unwrap().unwrap();
	let beside = snapshot.root().parent().unwrap().to_path_buf();
	let link = |name: &str| fs::read_link(beside.join(name)).ok();
	assert_eq!(link("typos.toml"), Some(sandbox.path("typos.toml")));
	assert_eq!(link("deny"), Some(sandbox.path("deny")));
	assert_eq!(link("gone"), None);
	drop(snapshot);
	drop(workspace.snapshot(&CopyRequest::default()).unwrap());
	assert_eq!(link("typos.toml"), None);
	assert!(sandbox.path("typos.toml").exists() && sandbox.path("deny").exists());
}

#[test]
fn ignored_file_of_a_placed_environment_is_not_written_through_its_link() {
	let sandbox = Sandbox::new();
	let folder = sandbox.root.join(".venv");
	sandbox.write("check.toml", PLAIN);
	sandbox.write(".gitignore", ".venv/\nown/\n");
	sandbox.commit("first");
	environment(&sandbox, &folder);
	sandbox.write("own/a", "1");
	let seen = || fs::metadata(folder.join("bin/python")).unwrap();
	let before = (seen().ino(), seen().ctime_nsec());
	let snapshot = sandbox
		.ready(&staged())
		.snapshot(&CopyRequest {
			environment_list: vec![folder.clone()],
			ignored_list: [".venv/bin/python", ".venv/pyvenv.cfg", "own/a"]
				.map(PathBuf::from)
				.to_vec(),
			..CopyRequest::default()
		})
		.unwrap()
		.unwrap();
	let copy = snapshot.root();
	assert!(copy.join(".venv/bin").is_symlink());
	assert!(copy.join(".venv/lib/python3.13").is_dir());
	assert_eq!(fs::read_to_string(copy.join("own/a")).unwrap(), "1");
	assert_eq!((seen().ino(), seen().ctime_nsec()), before);
}
