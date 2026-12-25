use std::fs;

use crate::sandbox::Sandbox;

const NONE: [&str; 0] = [];

#[test]
fn unchanged_project_starts_only_the_build() {
	let sandbox = Sandbox::new();
	let first = sandbox.passed();
	assert_eq!(first.run_list(), ["part", "tool::bin/tool", "tool::run"]);
	assert_eq!(first.report().test_passed, 3);
	let before = fs::read_dir(sandbox.root()).unwrap().count();
	let second = sandbox.passed();
	assert_eq!(second.run_list(), NONE);
	assert_eq!(second.label_list, ["build"]);
	assert_eq!(second.report().coverage, first.report().coverage);
	assert_eq!(fs::read_dir(sandbox.root()).unwrap().count(), before);
}

#[test]
fn code_of_a_library_runs_its_tests_and_the_tests_that_reach_it() {
	let sandbox = Sandbox::new();
	drop(sandbox.passed());
	sandbox.replace("part/src/lib.rs", "number * 2", "2 * number");
	assert_eq!(sandbox.passed().run_list(), ["part", "tool::run"]);
}

#[test]
fn reverted_edit_starts_only_the_build() {
	let sandbox = Sandbox::new();
	drop(sandbox.passed());
	sandbox.replace("part/src/lib.rs", "number * 2", "2 * number");
	sandbox.replace("part/src/lib.rs", "2 * number", "number * 2");
	let outcome = sandbox.passed();
	assert!(outcome.report().text.starts_with("built (2): part, tool\n"));
	assert_eq!(outcome.label_list, ["build"]);
}

#[test]
fn comment_that_moves_no_line_runs_only_the_tests_of_its_package() {
	let sandbox = Sandbox::new();
	drop(sandbox.passed());
	sandbox.replace(
		"part/src/lib.rs",
		"#[cfg(test)]\n",
		"#[cfg(test)] // here\n",
	);
	let outcome = sandbox.passed();
	assert!(outcome.report().text.starts_with("built (2): part, tool\n"));
	assert_eq!(outcome.run_list(), ["part"]);
}

#[test]
fn changed_program_runs_the_test_that_starts_it() {
	let sandbox = Sandbox::new();
	drop(sandbox.passed());
	sandbox.replace("tool/src/main.rs", "part::double(4)", "4 + 4");
	assert_eq!(sandbox.passed().run_list(), ["tool::bin/tool", "tool::run"]);
}

#[test]
fn changed_test_file_runs_only_its_binary() {
	let sandbox = Sandbox::new();
	drop(sandbox.passed());
	sandbox.replace("part/src/part_test.rs", "half(8), 4", "half(6), 3");
	assert_eq!(sandbox.passed().run_list(), ["part"]);
}

#[test]
fn changed_integration_test_runs_the_binaries_of_its_package() {
	let sandbox = Sandbox::new();
	drop(sandbox.passed());
	sandbox.replace("tool/tests/run.rs", "tool_prints", "tool_writes");
	assert_eq!(sandbox.passed().run_list(), ["tool::bin/tool", "tool::run"]);
}
