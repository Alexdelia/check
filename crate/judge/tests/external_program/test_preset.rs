use verdict::JudgeEnd;

use crate::steady_step::SteadyStep;
use crate::workspace::{Workspace, assert_failed, passed_note};

const SETTING: &str = "[check.test]\nconfig = \"nextest.toml\"\n";

fn with_test(content: &str) -> Workspace {
	let workspace = Workspace::new(SETTING);
	workspace.write("tests/more.rs", content);
	workspace
}

#[test]
fn good_workspace_passes_and_is_recalled() {
	let workspace = Workspace::new(SETTING);
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"1 test, 1 of 1 binaries run"
	);
	let step = SteadyStep::default();
	assert_eq!(
		passed_note(&workspace.judge_with(&step).judgment),
		"0 of 1 binaries run"
	);
	assert_eq!(step.label_list(), ["build"]);
	workspace.write("nextest.toml", "[profile.default]\nretries = 1\n");
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"1 test, 1 of 1 binaries run"
	);
}

#[test]
fn failing_test_fails_until_it_is_repaired() {
	let workspace = with_test("#[test]\nfn more() {\n\tassert_eq!(part::double(1), 3);\n}\n");
	for note in [
		"2 tests, 2 of 2 binaries run",
		"1 test, 1 of 2 binaries run",
	] {
		let judged = workspace.judge();
		assert_eq!(judged.judgment.note.as_deref(), Some(note));
		drop(assert_failed(&judged.judgment, true));
		let finding = &judged.judgment.failed_list[0].failure.finding_list[0];
		assert_eq!(finding.place(), "tests/more.rs:3:5", "{finding:#?}");
	}
	workspace.write(
		"tests/more.rs",
		"#[test]\nfn more() {\n\tassert_eq!(part::double(1), 2);\n}\n",
	);
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"2 tests, 2 of 2 binaries run"
	);
}

#[test]
fn workspace_that_does_not_build_fails() {
	let workspace = with_test("#[test]\nfn more() {\n\tlet word: u32 = \"\";\n}\n");
	assert_eq!(
		assert_failed(&workspace.judge().judgment, true),
		"mismatched types: expected `u32`, found `&str`"
	);
}

#[test]
fn ignored_test_never_passes_unseen() {
	let workspace = with_test("#[test]\n#[ignore]\nfn more() {\n\tpanic!();\n}\n");
	let judgment = workspace.judge().judgment;
	if judgment.passed() {
		assert_eq!(
			passed_note(&judgment),
			"1 test, 1 ignored, 2 of 2 binaries run"
		);
	} else {
		assert!(matches!(judgment.end, JudgeEnd::Broken(_)));
		assert_eq!(judgment.passed_list, []);
	}
}

#[test]
fn workspace_without_a_test_is_told() {
	let workspace = Workspace::new(SETTING);
	workspace.write(
		"src/lib.rs",
		"pub fn double(number: u32) -> u32 {\n\tnumber * 2\n}\n",
	);
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"0 tests, 1 of 1 binaries run"
	);
}

#[test]
fn flaky_test_passes_only_with_the_retries_of_the_project() {
	let workspace = with_test(
		"#[test]\nfn more() {\n\tassert_eq!(std::env::var(\"NEXTEST_ATTEMPT\").as_deref(), Ok(\"2\"));\n}\n",
	);
	drop(assert_failed(&workspace.judge().judgment, true));
	workspace.write("nextest.toml", "[profile.default]\nretries = 1\n");
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"2 tests, 2 of 2 binaries run"
	);
}
