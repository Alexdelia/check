use std::path::Path;
use std::thread;

use rust::CoverageCount;
use serde_json::Value;

use crate::program::run;
use crate::sandbox::Sandbox;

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
		let report = sandbox.run().report().clone();
		(report.coverage.unwrap(), theirs.join().unwrap())
	});
	let export: Value = serde_json::from_slice(&output.stdout).unwrap();
	let total = &export["data"][0]["totals"];
	assert_eq!(
		(ours.function, ours.line, ours.region),
		(
			count(total, "functions"),
			count(total, "lines"),
			count(total, "regions")
		)
	);
	assert!(ours.region.covered < ours.region.total);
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
