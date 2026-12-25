use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::dependency_file::{listed_source_list, source_list};

struct Target(TempDir);

impl Target {
	fn new(file_list: &[(&str, &str)]) -> Self {
		let target = Self(TempDir::new().unwrap());
		for (name, content) in file_list {
			let path = target.path(name);
			fs::create_dir_all(path.parent().unwrap()).unwrap();
			fs::write(path, content).unwrap();
		}
		target
	}

	fn path(&self, name: &str) -> PathBuf {
		self.0.path().join(name)
	}

	fn source_list(&self, name: &str) -> Vec<String> {
		source_list(&self.path(name), "one")
	}
}

#[test]
fn only_the_rule_of_each_source_is_read() {
	let content = b"/t/one.d: src/lib.rs a\\ b.txt\n\nsrc/lib.rs:\na\\ b.txt:\n# env-dep:X=a:\n";
	assert_eq!(listed_source_list(content), ["src/lib.rs", "a b.txt"]);
}

#[test]
fn library_is_named_without_its_prefix() {
	let target = Target::new(&[
		("debug/build/one/1/out/libone-1.rlib", "x"),
		("debug/build/one/1/out/one-1.d", "src/lib.rs:\n"),
		("debug/build/one/2/out/library", "x"),
		("debug/build/one/2/out/library.d", "src/library.rs:\n"),
	]);
	assert_eq!(
		target.source_list("debug/build/one/1/out/libone-1.rlib"),
		["src/lib.rs"]
	);
	assert_eq!(
		target.source_list("debug/build/one/2/out/library"),
		["src/library.rs"]
	);
}

#[test]
fn file_placed_elsewhere_is_traced_to_its_unit() {
	let target = Target::new(&[
		("debug/build/one/1/out/tool-1", "x"),
		("debug/build/one/1/out/tool-1.d", "src/main.rs:\n"),
		("debug/build/one/2/out/tool-2", "x"),
		("debug/build/one/2/out/tool-2.d", "src/other.rs:\n"),
		("debug/examples/tool.d", "/t/tool: src/main.rs\n"),
	]);
	fs::create_dir_all(target.path("debug/examples")).unwrap();
	for (unit, placed) in [
		("debug/build/one/1/out/tool-1", "debug/tool"),
		("debug/build/one/2/out/tool-2", "debug/examples/tool"),
	] {
		fs::hard_link(target.path(unit), target.path(placed)).unwrap();
	}
	assert_eq!(target.source_list("debug/tool"), ["src/main.rs"]);
	assert_eq!(target.source_list("debug/examples/tool"), ["src/other.rs"]);
}

#[test]
fn copy_is_traced_by_its_name_and_the_older_layout_is_known() {
	let target = Target::new(&[
		("debug/libone.so", "x"),
		("debug/build/one/1/out/libone.so", "x"),
		("debug/build/one/1/out/one.d", "src/lib.rs:\n"),
		("debug/deps/tool-3", "x"),
		("debug/deps/tool-3.d", "src/main.rs:\n"),
		("debug/lost", "x"),
	]);
	fs::hard_link(target.path("debug/deps/tool-3"), target.path("debug/tool")).unwrap();
	assert_eq!(target.source_list("debug/libone.so"), ["src/lib.rs"]);
	assert_eq!(target.source_list("debug/tool"), ["src/main.rs"]);
	assert_eq!(target.source_list("debug/lost"), Vec::<String>::new());
}
