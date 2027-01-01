use crate::nextest::nextest;
use crate::reader::Reading;

const SUMMARY: &str = "     Summary [   0.010s] 3 tests run: 1 passed, 2 failed, 0 skipped\n";

fn reading(failed: &[&str], failed_count: Option<u64>, test_count: Option<u64>) -> Reading {
	Reading {
		failed: failed.iter().map(ToString::to_string).collect(),
		failed_count,
		test_count,
	}
}

#[test]
fn a_test_is_named_once_per_program() {
	let list = "        FAIL [   0.004s] (1/3) just::bin/just a::two\n     SIGABRT [   0.004s] (2/3) just a::two\n";
	let text =
		format!("{list}        PASS [   0.004s] (3/3) just a::one\n------------\n{SUMMARY}{list}");
	assert_eq!(
		nextest(&text),
		reading(&["a::two", "a::two"], Some(2), Some(3))
	);
}

#[test]
fn every_way_a_test_fails_is_known() {
	for status in [
		"FAIL",
		"FAIL + LEAK",
		"FLKY-FL 2/2",
		"LEAK-FAIL",
		"SIGABRT",
		"SIGBUS",
		"SIGILL",
		"SIGKILL",
		"SIGTRAP",
		"TIMEOUT",
		"XFAIL",
	] {
		let line = format!("  {status} [   0.004s] (1/3) just a::two\n");
		assert_eq!(nextest(&line), reading(&["a::two"], None, None), "{status}");
		let listed = nextest(&format!("{SUMMARY}{line}"));
		assert_eq!(listed.failed, ["a::two"], "{status}");
	}
	for status in [
		"PASS",
		"LEAK",
		"SLOW",
		"START",
		"SKIP",
		"TERMINATING",
		"TIMEOUT-PASS",
		"TMPASS",
		"TRY 1 FAIL",
		"TRY 2 PASS",
		"FLAKY 2/3",
		"    Finished `test` profile",
	] {
		let line = format!("  {status} [   0.004s] (1/3) just a::two\n");
		assert_eq!(nextest(&line), reading(&[], None, None), "{status}");
	}
}

#[test]
fn the_last_try_below_the_summary_is_the_failure() {
	for status in ["FAIL", "SIGABRT", "SIG 45", "TIMEOUT", "TMT", "FAIL + LEAK"] {
		let text = format!(
			"  TRY 1 FAIL [   0.022s] (1/2) retry shaky\n  TRY 2 PASS [   0.022s] (1/2) retry shaky\n  TRY 1 FAIL [   0.022s] (2/2) retry bad\n{SUMMARY}  TRY 2 {status} [   0.018s] (2/2) retry bad\n   FLAKY 2/2 [   0.018s] (1/2) retry shaky\n"
		);
		assert_eq!(nextest(&text).failed, ["bad"], "{status}");
	}
	let passed = format!("{SUMMARY}  TRY 2 PASS [   0.018s] (2/2) retry good\n");
	assert_eq!(nextest(&passed).failed, Vec::<String>::new());
}

#[test]
fn what_a_test_prints_is_no_name() {
	let printed = "    ERROR [x] some word\n    ERROR [12] some word\n    FAIL [   0.004s] (1/3) printed name\n";
	let status = "        FAIL [   0.004s] (1/1) retry bad\n";
	let text = format!("{status}{printed}{SUMMARY}{status}    ERROR [x] some word\n");
	assert_eq!(nextest(&text).failed, ["bad"]);
	let compile_error = "error: unexpected token\n  |     ERROR [x] { }\n  ERROR [x] { }\n";
	assert_eq!(nextest(compile_error), reading(&[], None, None));
}

#[test]
fn several_runs_in_one_text_are_read_together() {
	let run = |name: &str| {
		format!(
			" Nextest run ID 1 with nextest profile: default\n    FAIL [   0.004s] printed name\n{SUMMARY}        FAIL [   0.004s] (1/3) just {name}\n"
		)
	};
	let text = [run("a::one"), run("a::two")].concat();
	assert_eq!(
		nextest(&text),
		reading(&["a::one", "a::two"], Some(4), Some(6))
	);
}

#[test]
fn the_summary_tells_how_many_failed_in_all() {
	let text = "     Summary [   0.010s] 9 tests run: 3 passed, 1 failed, 2 exec failed, 3 timed out, 0 skipped\n";
	assert_eq!(nextest(text).failed_count, Some(6));
	let few = "     Summary [   0.010s] 5 tests run: 3 passed, 2 exec failed, 0 skipped\n";
	assert_eq!(nextest(few).failed_count, Some(2));
}
