use std::path::{Path, PathBuf};

use crate::preset::test_support::Request;
use crate::test_support::sample_load::load_repository;
use crate::{FILE_NAME, FileRule};

const PACKAGE: &str = "[package]\nname = \"x\"\n";

fn directory_list(request: &Request) -> Option<Vec<PathBuf>> {
	let found = request.reach("clippy").directory_list;
	assert_eq!(
		request.clone().listed().reach("clippy").directory_list,
		found
	);
	found.map(|mut list| {
		list.sort();
		list
	})
}

fn path_list(list: &[&str]) -> Vec<PathBuf> {
	list.iter().map(PathBuf::from).collect()
}

fn input(file_list: &[(&str, &str)], setting: &str) -> FileRule {
	load_repository(&[&[(FILE_NAME, setting)], file_list].concat())
		.unwrap()
		.check_list
		.remove(0)
		.input
		.unwrap()
}

#[test]
fn check_of_the_root_reads_everything() {
	assert_eq!(directory_list(&Request::default()), None);
	let member = Request::default()
		.directory("crate/a")
		.file("Cargo.toml", "[workspace]\nmembers = [\"crate/*\"]\n")
		.file("crate/a/Cargo.toml", PACKAGE);
	assert_eq!(directory_list(&member), None);
}

#[test]
fn package_apart_reads_its_own_folder() {
	let request = Request::default()
		.directory("tool/a")
		.file("tool/a/Cargo.toml", PACKAGE);
	assert_eq!(directory_list(&request), Some(path_list(&["tool/a"])));
	let left_out = request.file(
		"Cargo.toml",
		"[workspace]\nmembers = [\"crate/*\"]\nexclude = [\"tool\"]\n",
	);
	assert_eq!(directory_list(&left_out), Some(path_list(&["tool/a"])));
}

#[test]
fn member_of_a_nested_workspace_reads_that_workspace() {
	let request = Request::default()
		.directory("app/crate/a")
		.file("app/Cargo.toml", "[workspace]\nmembers = [\"crate/*\"]\n")
		.file("app/crate/a/Cargo.toml", PACKAGE);
	assert_eq!(directory_list(&request), Some(path_list(&["app"])));
}

#[test]
fn path_dependency_is_followed_through_others() {
	let request = Request::default()
		.directory("app")
		.file(
			"app/Cargo.toml",
			"[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../lib/b\" }\n",
		)
		.file(
			"lib/b/Cargo.toml",
			"[package]\nname = \"b\"\n[target.'cfg(unix)'.dependencies]\nc = { path = \"../c\" }\n",
		)
		.file(
			"lib/c/Cargo.toml",
			"[package]\nname = \"c\"\n[dev-dependencies]\na = { path = \"../../app\" }\n",
		);
	assert_eq!(
		directory_list(&request),
		Some(path_list(&["app", "lib/b", "lib/c"]))
	);
}

#[test]
fn input_of_a_nested_check_holds_what_its_build_reads() {
	let file_list = [
		(
			"app/Cargo.toml",
			"[package]\nname = \"a\"\nedition = \"2024\"\n[dependencies]\nb = { path = \"../b\" }\n",
		),
		("app/src/lib.rs", "include_str!(\"../../note/a.md\")"),
		("app/README.md", ""),
		(
			"b/Cargo.toml",
			"[package]\nname = \"b\"\nreadme = \"README.md\"\n",
		),
		("b/README.md", ""),
		("note/a.md", ""),
		("note/b.md", ""),
	];
	let rule = input(&file_list, "[check.clippy]\ndirectory = \"app\"\n");
	for path in [
		"app/src/lib.rs",
		"app/asset/a.png",
		"b/src/lib.rs",
		"b/README.md",
		"note/a.md",
		"flake.lock",
	] {
		assert!(rule.selects(Path::new(path)), "{path}");
	}
	for path in [
		"src/lib.rs",
		"note/b.md",
		"app/NOTE.md",
		"Cargo.toml",
		"c/flake.lock",
	] {
		assert!(!rule.selects(Path::new(path)), "{path}");
	}
}

#[test]
fn own_input_adds_to_a_nested_check() {
	let rule = input(
		&[("app/Cargo.toml", PACKAGE)],
		"[check.clippy]\ndirectory = \"app\"\ninput = [\"/hook.nix\", \"!/app/target/**\"]\n",
	);
	assert!(rule.selects(Path::new("hook.nix")));
	assert!(rule.selects(Path::new("app/src/lib.rs")));
	assert!(!rule.selects(Path::new("app/target/debug/a")));
}

#[test]
fn file_above_a_nested_check_is_read_once_a_source_names_it() {
	let file_list = [
		("sub/a/Cargo.toml", PACKAGE),
		(
			"sub/a/src/lib.rs",
			"include_str!(\"../../../shared.txt\"); include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../data\"));",
		),
		("sub/data/x.bin", ""),
		("shared.txt", ""),
		("other.txt", ""),
		("other/shared.txt", ""),
	];
	for name in ["clippy", "test"] {
		let setting = format!("[check.{name}]\ndirectory = \"sub/a\"\n");
		let rule = input(&file_list, &setting);
		for path in ["shared.txt", "sub/data/x.bin"] {
			assert!(rule.selects(Path::new(path)), "{name} {path}");
		}
		for path in ["other.txt", "other/shared.txt"] {
			assert!(!rule.selects(Path::new(path)), "{name} {path}");
		}
	}
}

#[test]
fn dependency_in_a_submodule_or_behind_a_link_brings_its_entry() {
	let submodule = Request::default()
		.directory("a")
		.file(
			"a/Cargo.toml",
			"[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../part/sub/b\" }\n",
		)
		.file("part/other.txt", "")
		.file("c/Cargo.toml", PACKAGE)
		.unlisted(
			"part/sub/b/Cargo.toml",
			"[package]\nname = \"b\"\n[dependencies]\nc = { path = \"../../../c\" }\n",
		)
		.listed();
	let mut found = submodule.reach("clippy").directory_list.unwrap();
	found.sort();
	assert_eq!(found, path_list(&["a", "c", "part/sub", "part/sub/b"]));
}
