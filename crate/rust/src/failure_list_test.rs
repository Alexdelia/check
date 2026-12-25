use finding::Finding;

use crate::test_support::{Project, ran_with, test_end, test_log};

fn panic(line: u32) -> String {
	format!("thread 't' (1) panicked at crate/one/src/lib.rs:{line}:2:\nbad {line}\n")
}

#[test]
fn failures_are_sorted_by_place_and_the_log_holds_the_whole_output() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		(label == "test").then(|| {
			test_end(
				100,
				&[
					test_log("two", "run", &[("failed", "lost\n")]),
					test_log(
						"one",
						"one",
						&[("failed", &panic(9)), ("failed", &panic(2))],
					),
				],
			)
		})
	});
	let report = project.report(&step);
	let at = |test: &str, line: u32| {
		Finding::error(format!("{test}: bad {line}"))
			.coded("one")
			.at("crate/one/src/lib.rs")
			.line(line)
			.column(2)
	};
	assert_eq!(
		report.finding_list,
		[
			Finding::error("t0: failed").coded("two::run"),
			at("t1", 2),
			at("t0", 9),
		]
	);
	assert_eq!(report.coverage, None);
	for part in [
		"tests: 0 passed, 3 failed, 0 ignored",
		"FAILED two::run t0 (0.500 s)\nlost\n",
		&format!("FAILED one::one t0 (0.500 s)\n{}", panic(9)),
		"crate/one/src/lib.rs:2:2: t1: bad 2\n",
		"cargo nextest\nStarting 3 tests",
	] {
		assert!(report.text.contains(part), "{part}\n---\n{}", report.text);
	}
}

#[test]
fn unfinished_binary_is_a_finding_and_is_not_recorded() {
	let project = Project::new();
	let log = test_log("one", "one", &[("ok", ""), ("ok", "")]);
	let cut = log.lines().take(2).collect::<Vec<_>>().join("\n");
	let step = project.tool_step(|label, _| {
		(label == "test").then(|| ran_with(100, &cut, "Starting 2 tests across 3 binaries\n"))
	});
	assert_eq!(
		project.report(&step).finding_list,
		[Finding::error("only 1 of 2 tests ended").coded("one")]
	);
	assert_eq!(project.memory.pass_count(), 2);
}

#[test]
fn cause_from_the_report_of_nextest_is_told() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		(label == "test").then(|| {
			project.write(
				"scratch/store/default/check.xml",
				r#"<testcase name="t0" classname="two::bin/two"><failure type="test timeout"/></testcase>"#,
			);
			test_end(100, &[test_log("two", "two", &[("failed", "")])])
		})
	});
	assert_eq!(
		project.report(&step).finding_list,
		[Finding::error("t0: timed out after 0.5 s").coded("two::bin/two")]
	);
}
