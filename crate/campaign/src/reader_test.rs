use crate::reader::{Reader, Reading};

fn reading(failed: &[&str], test_count: Option<u64>) -> Reading {
	Reading {
		failed: failed.iter().map(ToString::to_string).collect(),
		failed_count: None,
		test_count,
	}
}

#[test]
fn cargo_names_and_counts_over_every_program() {
	let text = "running 3 tests\ntest a::one ... ok\ntest a::two ... FAILED\ntest b - should panic ... FAILED\ntest a::six ... ignored\n\ntest result: FAILED. 1 passed; 2 failed; 1 ignored; 0 measured\n\ntest a::two ... FAILED\ntest result: FAILED. 0 passed; 1 failed; 0 ignored\n";
	assert_eq!(
		Reader::Cargo.read(text),
		reading(&["a::two", "a::two", "b - should panic"], Some(4))
	);
}

#[test]
fn a_compile_error_has_no_count() {
	assert_eq!(
		Reader::Cargo.read("error[E0425]: cannot find value\n"),
		reading(&[], None)
	);
}

#[test]
fn nextest_names_a_test_once_per_program() {
	let text = "        FAIL [   0.004s] (1/3) just::bin/just a::two\n     SIGABRT [   0.004s] (2/3) just a::two\n        PASS [   0.004s] (3/3) just a::one\n------------\n     Summary [   0.010s] 3 tests run: 1 passed, 2 failed, 0 skipped\n        FAIL [   0.004s] (1/3) just::bin/just a::two\n";
	assert_eq!(
		Reader::Nextest.read(text),
		Reading {
			failed_count: Some(2),
			..reading(&["a::two", "a::two"], Some(3))
		}
	);
}

#[test]
fn nextest_knows_every_way_a_test_fails() {
	for status in [
		"FAIL",
		"FAIL + LEAK",
		"LEAK-FAIL",
		"SIGABRT",
		"SIGBUS",
		"SIGILL",
		"SIGKILL",
		"SIGTRAP",
		"TIMEOUT",
		"XFAIL",
	] {
		let text = format!("  {status} [   0.004s] (1/3) just a::two\n");
		assert_eq!(
			Reader::Nextest.read(&text),
			reading(&["a::two"], None),
			"{status}"
		);
	}
	for status in [
		"PASS",
		"LEAK",
		"SLOW",
		"START",
		"SKIP",
		"TERMINATING",
		"TRY 1 FAIL",
		"TRY 2 PASS",
		"FLAKY 2/3",
		"    Finished `test` profile",
	] {
		let text = format!("  {status} [   0.004s] (1/3) just a::two\n");
		assert_eq!(Reader::Nextest.read(&text), reading(&[], None), "{status}");
	}
}

#[test]
fn nextest_tells_how_many_failed_in_all() {
	let text = "     Summary [   0.010s] 9 tests run: 3 passed, 1 failed, 2 exec failed, 3 timed out, 0 skipped\n";
	assert_eq!(Reader::Nextest.read(text).failed_count, Some(6));
	let few = "     Summary [   0.010s] 5 tests run: 3 passed, 2 exec failed, 0 skipped\n";
	assert_eq!(Reader::Nextest.read(few).failed_count, Some(2));
}

#[test]
fn pytest_names_failures_and_errors() {
	let text = "ERROR    app:app.py:12 - in a captured log\n==== short test summary info ====\nFAILED tests/test_a.py::test_x[a-b] - assert 1 == 2\nERROR tests/test_b.py - ImportError\n==== 1 failed, 20 passed, 2 skipped, 1 error in 0.35s ====\nERROR    app:app.py:12 - in the next run\n==== 4 passed in 0.10s ====\n";
	assert_eq!(
		Reader::Pytest.read(text),
		reading(
			&["tests/test_a.py::test_x[a-b]", "tests/test_b.py"],
			Some(25)
		)
	);
}

#[test]
fn bats_is_read_as_tap_and_as_plain_text() {
	let tap = "1..3\nok 1 first\nnot ok 2 second one in 12ms\n# (in test file a.bats, line 3)\nok 3 third # skip\n";
	assert_eq!(Reader::Bats.read(tap), reading(&["second one"], Some(3)));
	let pretty = " \u{2713} first\n \u{2717} second one\n\n2 tests, 1 failure\n";
	assert_eq!(Reader::Bats.read(pretty), reading(&["second one"], Some(2)));
}

#[test]
fn dart_events_are_joined_by_number() {
	let text = "{\"type\":\"testStart\",\"test\":{\"id\":3,\"name\":\"adds\"}}\n{\"type\":\"testStart\",\"test\":{\"id\":4,\"name\":\"loading /x/truth/repo/test/a.dart\"}}\n{\"type\":\"testDone\",\"testID\":4,\"result\":\"error\",\"hidden\":false}\n{\"type\":\"testDone\",\"testID\":3,\"result\":\"failure\",\"hidden\":false}\n{\"type\":\"testDone\",\"testID\":9,\"result\":\"error\",\"hidden\":false}\n";
	assert_eq!(
		Reader::DartJson.read(text),
		reading(
			&["a test without a name", "adds", "loading test/a.dart"],
			Some(3)
		)
	);
}

#[test]
fn the_own_log_of_a_test_run_is_read_whatever_the_plain_command() {
	let text = "built (1): just\n\ntest binaries to run: 1 of 2\n  run  just: changed\n\ntests: 4 passed, 1 failed, 2 ignored\n\nFAILED just a::two (0.004 s)\nassertion failed (left == right)\n";
	assert_eq!(Reader::Cargo.read_log(text), reading(&["a::two"], Some(5)));
	assert_eq!(
		Reader::Cargo.read_log("test binaries to run: 0 of 2\n"),
		reading(&[], Some(0))
	);
}
