use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::BuiltSource;

const UNIT: &str = "target/debug/build/one/0123456789abcdef";

fn write(root: &Path, name: &str, content: &str) {
	let path = root.join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, content).unwrap();
}

fn read(root: &Path, directory: &str) -> Vec<PathBuf> {
	BuiltSource {
		base_list: &Path::new(directory)
			.ancestors()
			.map(Path::to_path_buf)
			.collect::<Vec<_>>(),
		package_list: &[PathBuf::from("sub/one"), PathBuf::from("sub/two")],
		root,
		target_dir: &root.join("target"),
		unit_set: None,
	}
	.read()
	.unwrap()
	.into_iter()
	.map(|path| path.strip_prefix(root).unwrap().to_path_buf())
	.collect()
}

#[test]
fn every_unit_tells_what_it_was_built_from() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	for name in ["sub/one/src/lib.rs", "sub/one/data.txt", "sub/shared.txt"] {
		write(root, name, "");
	}
	write(root, "sub/one/Cargo.toml", "[package]\nname = \"one\"\n");
	write(root, "sub/two/Cargo.toml", "[package]\nname = \"two\"\n");
	let source = format!(
		"one/src/lib.rs:\none/src/../../shared.txt:\n{root}/target/made.rs:\n/nix/store/x/lib.rs:\n",
		root = root.display()
	);
	write(root, &format!("{UNIT}/out/one.d"), &source);
	write(
		root,
		&format!("{UNIT}/run/stdout"),
		"cargo::rerun-if-changed=data.txt\n",
	);
	assert_eq!(
		read(root, "sub/one"),
		["sub/one/data.txt", "sub/one/src/lib.rs", "sub/shared.txt"].map(PathBuf::from)
	);
}

#[test]
fn older_layout_of_the_target_is_read_too() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	write(root, "sub/one/Cargo.toml", "[package]\nname = \"one\"\n");
	write(root, "target/debug/deps/one-1.d", "src/lib.rs:\n");
	write(
		root,
		"target/debug/build/one-1/output",
		"cargo:rerun-if-changed=data.txt\n",
	);
	assert_eq!(
		read(root, ""),
		["src/lib.rs", "sub/one/data.txt"].map(PathBuf::from)
	);
}

#[test]
fn folder_that_is_not_there_was_built_from_nothing() {
	let folder = TempDir::new().unwrap();
	assert_eq!(read(folder.path(), ""), Vec::<PathBuf>::new());
}
