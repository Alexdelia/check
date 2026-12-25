use std::path::Path;

use crate::sandbox::Sandbox;

#[test]
fn changed_data_file_fails_its_reader() {
	let sandbox = Sandbox::new();
	drop(sandbox.passed());
	sandbox.write("part/answer.snap", "43");
	let failed = sandbox.run();
	let report = failed.report();
	assert!(!report.passed);
	assert_eq!(report.coverage, None);
	assert_eq!((report.test_failed, report.test_passed), (1, 2));
	assert_eq!(failed.run_list(), ["part", "tool::bin/tool", "tool::run"]);
	let finding = &report.finding_list[0];
	assert_eq!(report.finding_list.len(), 1);
	assert_eq!(
		finding.path.as_deref(),
		Some(Path::new("part/src/part_test.rs"))
	);
	assert_eq!(finding.line, Some(8));
	assert_eq!(
		finding.message,
		"part_test::answer: assertion `left == right` failed"
	);
	assert_eq!(
		finding.detail.as_deref(),
		Some("left: \"42\"\nright: \"43\"")
	);
}

#[test]
fn failed_binary_runs_again_until_it_is_fixed() {
	let mut sandbox = Sandbox::new();
	sandbox.coverage = None;
	sandbox.write("part/answer.snap", "43");
	assert!(!sandbox.run().report().passed);
	let again = sandbox.run();
	assert!(!again.report().passed);
	assert_eq!(again.run_list(), ["part"]);
	sandbox.replace("part/src/part_test.rs", "double(21)", "(double(21) + 1)");
	assert_eq!(sandbox.passed().run_list(), ["part"]);
}

#[test]
fn build_error_is_a_finding_and_its_fix_builds() {
	let sandbox = Sandbox::new();
	sandbox.replace("part/src/lib.rs", "number * 2", "numbr * 2");
	let broken = sandbox.run();
	let report = broken.report();
	assert!(!report.passed);
	assert_eq!(broken.label_list, ["metadata", "build", "build"]);
	let finding = &report.finding_list[0];
	assert_eq!(finding.path.as_deref(), Some(Path::new("part/src/lib.rs")));
	assert_eq!(finding.line, Some(2));
	assert!(finding.message.contains("numbr"), "{finding:?}");
	sandbox.replace("part/src/lib.rs", "numbr * 2", "number * 2");
	assert_eq!(sandbox.passed().report().test_passed, 3);
}
