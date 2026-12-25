use std::fs;

use tempfile::TempDir;

use crate::script_run::{ScriptRun, is_silent};

fn may_read(script: &str, watched_list: &[&str], path: &str) -> bool {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	let package = root.join("a");
	fs::create_dir_all(&package).unwrap();
	fs::write(package.join("build.rs"), script).unwrap();
	ScriptRun {
		is_silent: watched_list.is_empty(),
		watched_list: watched_list.iter().map(|name| root.join(name)).collect(),
		package,
	}
	.may_read(&root.join(path))
}

#[test]
fn file_that_no_instruction_names_may_be_read() {
	let watched_list = ["a/build.rs", "a/data"];
	assert!(may_read("", &watched_list, "proto/x.proto"));
	assert!(may_read("", &watched_list, "a/x.txt"));
	assert!(!may_read("", &watched_list, "a/data/x.txt"));
	assert!(!may_read("", &watched_list, "a/src/lib.rs"));
	assert!(!may_read("", &watched_list, "Cargo.lock"));
}

#[test]
fn silent_script_is_run_again_for_its_package() {
	assert!(!may_read("", &[], "a/x.txt"));
	assert!(may_read("", &[], "proto/x.proto"));
	assert!(is_silent("cargo:rustc-cfg=x\n"));
	assert!(!is_silent("cargo::rerun-if-env-changed=X\n"));
}

#[test]
fn script_that_names_sources_or_walks_may_read_them() {
	for script in [
		"read(\"../b/src/lib.rs\")",
		"read(\"../Cargo.toml\")",
		"read_dir(x)",
	] {
		assert!(
			may_read(script, &["a/build.rs"], "b/src/lib.rs"),
			"{script}"
		);
	}
	let declaring = "println!(\"cargo::rerun-if-changed=build.rs\")";
	assert!(!may_read(declaring, &["a/build.rs"], "b/src/lib.rs"));
}
