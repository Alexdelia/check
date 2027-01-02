use std::ffi::OsStr;
use std::path::Path;

use crate::test_support::Sandbox;
use crate::{is_cache_state, is_type_memory, type_cache_around};

const TAG: &str =
	"Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag ";

fn sandbox() -> Sandbox {
	let sandbox = Sandbox::new();
	for (name, text) in [
		("mypy/CACHEDIR.TAG", "automatically created by mypy.\n"),
		("pytest/CACHEDIR.TAG", "created by pytest.\n"),
		("other/CACHEDIR.TAG", "created by uv.\n"),
	] {
		sandbox.write(name, &format!("{TAG}{text}"));
	}
	sandbox.write("html/.gitignore", "# Created by coverage.py\n*\n");
	for name in [
		"mypy/3.13/cache.0.db",
		"mypy/3.14/builtins.meta.ff",
		"mypy/3.12/wheel",
		"other/3.13/cache.db",
	] {
		sandbox.write(name, "");
	}
	sandbox
}

#[test]
fn what_a_tool_keeps_is_known_by_the_mark_of_its_folder_and_its_own_names() {
	let sandbox = sandbox();
	for name in [
		"mypy/3.13",
		"mypy/3.13/cache.0.db-shm",
		"mypy/3.14/a/b.meta.json",
		"mypy/CACHEDIR.TAG",
		"mypy/.gitignore",
		"pytest/v/cache/nodeids",
		"pytest/d/x",
		"pytest/v",
		"pytest/README.md",
		"html/status.json",
	] {
		assert!(is_cache_state(&sandbox.path(name)), "{name}");
	}
}

#[test]
fn what_somebody_else_keeps_beside_it_is_no_state_of_a_tool() {
	let sandbox = sandbox();
	for name in [
		"mypy",
		"mypy/a.whl",
		"mypy/3.12",
		"mypy/3.12/wheel",
		"mypy/3.x/a",
		"mypy/313/a",
		"mypy/v/cache",
		"pytest",
		"pytest/a",
		"pytest/3.13/cache.0.db",
		"html",
		"html/index.html",
		"other/3.13/cache.db",
		"other/v/cache/nodeids",
		"status.json",
	] {
		assert!(!is_cache_state(&sandbox.path(name)), "{name}");
	}
}

#[test]
fn cache_of_mypy_is_the_folder_of_1_python_version() {
	let sandbox = sandbox();
	let around = |name: &str| type_cache_around(&sandbox.path(name)).map(Path::to_path_buf);
	for name in ["mypy/3.13", "mypy/3.13/cache.0.db", "mypy/3.13/a/b"] {
		assert_eq!(around(name), Some(sandbox.path("mypy/3.13")), "{name}");
	}
	for name in ["mypy", "mypy/CACHEDIR.TAG", "mypy/3.12/wheel"] {
		assert_eq!(around(name), None, "{name}");
	}
}

#[test]
fn only_databases_and_their_index_are_the_memory_of_mypy() {
	for (name, expected) in [
		("cache.db", true),
		("cache.12.db", true),
		("cache.0.db-wal", true),
		("a.meta.ff", true),
		("__init__.meta.json", true),
		("a.data.ff", false),
		("cache.txt", false),
		("state.db", false),
		("CACHEDIR.TAG", false),
	] {
		assert_eq!(is_type_memory(OsStr::new(name)), expected, "{name}");
	}
}
