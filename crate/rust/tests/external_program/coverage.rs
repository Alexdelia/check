use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::thread;

use rust::CoverageCount;
use serde_json::Value;

use crate::program::run;
use crate::sandbox::{Outcome, Sandbox};

fn count(total: &Value, name: &str) -> CoverageCount {
	let number = |field: &str| total[name][field].as_u64().unwrap();
	CoverageCount {
		covered: number("covered"),
		total: number("count"),
	}
}

#[test]
fn coverage_of_a_deleted_test_does_not_count_any_more() {
	let sandbox = Sandbox::new();
	let first = sandbox.passed();
	let total = first.report().coverage.unwrap();
	assert_eq!((total.function.covered, total.function.total), (5, 5));
	assert_eq!((total.line.covered, total.line.total), (16, 16));
	sandbox.replace(
		"part/src/part_test.rs",
		"#[test]\nfn halved() {\n\tassert_eq!(half(8), 4);\n}\n",
		"",
	);
	sandbox.replace("part/src/part_test.rs", "{double, half}", "double");
	let outcome = sandbox.run();
	let report = outcome.report();
	assert_eq!(outcome.run_list(), ["part"]);
	assert_eq!(report.test_failed, 0);
	assert!(!report.passed);
	let message_list: Vec<&str> = report
		.finding_list
		.iter()
		.map(|finding| finding.message.as_str())
		.collect();
	assert_eq!(message_list[0], "not covered: `half` lines 5-7");
	assert!(
		message_list[1]
			.starts_with("lines 76.92% (10/13), floor 100%; functions 75.00% (3/4), floor 100%; ")
	);
	assert_eq!(message_list.len(), 2);
	assert_eq!(
		report.finding_list[0].path.as_deref(),
		Some(Path::new("part/src/lib.rs"))
	);
	assert_eq!(report.finding_list[0].line, Some(5));
}

fn assert_totals_of_cargo_llvm_cov(sandbox: &Sandbox) -> Outcome {
	let env_list: Vec<_> = sandbox
		.env_list()
		.into_iter()
		.chain([(
			"CARGO_TARGET_DIR".into(),
			sandbox.path("other-target").into(),
		)])
		.collect();
	let (ours, output) = thread::scope(|scope| {
		let theirs = scope.spawn(|| {
			run(
				"cargo",
				&[
					"llvm-cov",
					"nextest",
					"--workspace",
					"--json",
					"--summary-only",
					"--config-file",
					"nextest.toml",
				],
				&sandbox.root(),
				&env_list,
			)
		});
		(sandbox.run(), theirs.join().unwrap())
	});
	let export: Value = serde_json::from_slice(&output.stdout).unwrap();
	let total = &export["data"][0]["totals"];
	let coverage = ours.report().coverage.unwrap();
	assert_eq!(
		(coverage.function, coverage.line, coverage.region),
		(
			count(total, "functions"),
			count(total, "lines"),
			count(total, "regions")
		)
	);
	ours
}

#[test]
fn totals_are_those_of_cargo_llvm_cov() {
	let sandbox = Sandbox::new();
	sandbox.write(
		"part/tests/more.rs",
		"#[test]\nfn more() {\n\tassert_eq!(part::choose(1), 2);\n}\n",
	);
	sandbox.replace(
		"part/src/lib.rs",
		"#[cfg(test)]",
		"pub fn choose(number: u32) -> u32 {\n\tif number > 5 { number } else { double(number) }\n}\n\npub fn same<T>(value: T) -> T {\n\tvalue\n}\n\n#[cfg(test)]",
	);
	let outcome = assert_totals_of_cargo_llvm_cov(&sandbox);
	let region = outcome.report().coverage.unwrap().region;
	assert!(region.covered < region.total);
}

#[test]
fn totals_with_recalled_binaries_and_a_started_example_are_the_same() {
	let sandbox = Sandbox::new();
	sandbox.write(
		"part/examples/show.rs",
		"fn main() {\n\tprintln!(\"{}\", part::half(4));\n}\n",
	);
	sandbox.write(
		"part/tests/show.rs",
		"use std::process::Command;\n\n#[test]\nfn shown() {\n\tlet test = std::env::current_exe().unwrap();\n\tlet example = test.ancestors().map(|folder| folder.join(\"examples/show\")).find(|path| path.is_file()).unwrap();\n\tassert!(Command::new(example).status().unwrap().success());\n}\n",
	);
	sandbox.lock();
	assert!(sandbox.run().report().passed);
	sandbox.replace(
		"part/src/part_test.rs",
		"#[test]\nfn halved() {\n\tassert_eq!(half(8), 4);\n}\n",
		"",
	);
	sandbox.replace("part/src/part_test.rs", "{double, half}", "double");
	let edited = assert_totals_of_cargo_llvm_cov(&sandbox);
	assert_eq!(edited.run_list(), ["part", "part::show"]);
	assert!(edited.report().passed);
	sandbox.replace("part/examples/show.rs", "part::half(4)", "2");
	let uncovered = assert_totals_of_cargo_llvm_cov(&sandbox);
	assert_eq!(uncovered.run_list(), ["part", "part::show", "tool::run"]);
	assert!(!uncovered.report().passed);
}

#[test]
fn target_folder_built_without_coverage_is_built_again_with_it() {
	let mut sandbox = Sandbox::new();
	let floor = sandbox.coverage.take();
	drop(sandbox.passed());
	sandbox.coverage = floor;
	sandbox.target = "covered-target";
	let covered = sandbox.passed();
	let total = covered.report().coverage.unwrap();
	assert_eq!((total.line.covered, total.line.total), (16, 16));
	assert_eq!(sandbox.passed().label_list, ["build"]);
	sandbox.coverage = None;
	sandbox.target = "target";
	assert_eq!(sandbox.passed().report().coverage, None);
	let file_list: Vec<_> = fs::read_dir(sandbox.root().join("part"))
		.unwrap()
		.map(|entry| entry.unwrap().file_name())
		.filter(|name| name.to_string_lossy().ends_with("profraw"))
		.collect();
	assert_eq!(file_list, Vec::<OsString>::new());
}

#[test]
fn without_coverage_the_tests_run_plain() {
	let mut sandbox = Sandbox::new();
	sandbox.coverage = None;
	let outcome = sandbox.passed();
	assert_eq!(outcome.report().coverage, None);
	assert_eq!(outcome.report().test_passed, 3);
	assert_eq!(outcome.label_list, ["metadata", "build", "test"]);
	assert_eq!(sandbox.passed().label_list, ["build"]);
}
