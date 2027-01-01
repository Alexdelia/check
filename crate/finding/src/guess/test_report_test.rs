use crate::test_support::guessed_in;

const PATH_LIST: &[&str] = &["demo/a.py", "src/lib.rs", "test/a_test.dart", "test_a.py"];

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, text)
}

#[test]
fn failed_python_test_is_one_finding() {
	assert_eq!(
		read(concat!(
			"=================================== FAILURES ===================================\n",
			"___________________________________ test_add ___________________________________\n",
			"\n",
			"    def test_add():\n",
			">       assert add(1, 2) == 4\n",
			"E       assert 3 == 4\n",
			"E        +  where 3 = add(1, 2)\n",
			"\n",
			"test_a.py:5: AssertionError\n",
			"=========================== short test summary info ============================\n",
			"FAILED test_a.py::test_add - assert 3 == 4\n",
			"============================== 1 failed in 0.02s ===============================\n",
		)),
		["error test_a.py:5 assert 3 == 4 [-]\n+  where 3 = add(1, 2)\ntest_add"]
	);
}

#[test]
fn failed_dart_test_is_one_finding() {
	assert_eq!(
		read(concat!(
			"00:01 +1 -1: test/a_test.dart: adds [E]\n",
			"  Expected: <4>\n",
			"    Actual: <3>\n",
			"\n",
			"  package:matcher     expect\n",
			"  test/a_test.dart 5:7  main.<fn>\n",
			"\n",
			"00:01 +1 -1: Some tests failed.\n",
		)),
		["error test/a_test.dart:5:7 Expected: <4> [-]\nActual: <3>\nadds"]
	);
}

#[test]
fn trace_of_a_panic_adds_no_finding() {
	assert_eq!(
		read(concat!(
			"thread 'it_adds' (7) panicked at src/lib.rs:9:9:\n",
			"assertion `left == right` failed\n",
			"  left: 3\n",
			" right: 4\n",
			"stack backtrace:\n",
			"   0: __rustc::rust_begin_unwind\n",
			"             at /rustc/abc/library/std/src/panicking.rs:697:5\n",
			"   1: tool::it_adds\n",
			"             at ./src/lib.rs:9:9\n",
			"   2: tool::it_adds::{{closure}}\n",
			"             at ./src/lib.rs:8:16\n",
			"note: Some details are omitted\n",
		)),
		[concat!(
			"error src/lib.rs:9:9 thread 'it_adds' (7) panicked: ",
			"assertion `left == right` failed [-]\nleft: 3\nright: 4"
		)]
	);
}

#[test]
fn failed_example_of_a_document_is_one_finding() {
	assert_eq!(
		read(concat!(
			"test src/lib.rs - doc (line 5) ... FAILED\n",
			"\n",
			"failures:\n",
			"\n",
			"---- src/lib.rs - doc (line 5) stdout ----\n",
			"thread 'main' (7) panicked at src/lib.rs:5:1:\n",
			"assertion `left == right` failed\n",
			"  left: -1\n",
			"\n",
			"failures:\n",
			"    src/lib.rs - doc (line 5)\n",
			"\n",
			"test result: FAILED. 0 passed; 1 failed\n",
		)),
		[
			"error src/lib.rs:5:1 thread 'main' (7) panicked: assertion `left == right` failed [-]\nleft: -1"
		]
	);
}

#[test]
fn failed_test_nobody_told_before_is_told_by_the_summary() {
	assert_eq!(
		read(concat!(
			"demo/a.py:1:6: E501 line too long\n",
			"=========================== short test summary info ============================\n",
			"FAILED test_a.py::test_one - assert 1 == 2\n",
			"FAILED test_a.py::test_two\n",
			"ERROR test_a.py::test_three - ValueError: odd\n",
			"============================== 2 failed in 0.02s ===============================\n",
		)),
		[
			"error demo/a.py:1:6 line too long [E501]",
			"error test_a.py test_one - assert 1 == 2 [-]\ntest_two\ntest_three - ValueError: odd",
		]
	);
}

#[test]
fn summary_repeats_only_the_tests_that_were_told() {
	assert_eq!(
		read(concat!(
			"______________________________ TestA.test_one[3] _______________________________\n",
			"E       assert 3 == 4\n",
			"test_a.py:5: AssertionError\n",
			"_________________________ ERROR at setup of test_three _________________________\n",
			"E       ValueError: odd\n",
			"test_a.py:9: ValueError\n",
			"=========================== short test summary info ============================\n",
			"FAILED test_a.py::TestA::test_one[3] - assert 3 == 4\n",
			"FAILED test_a.py::test_two - assert 5 == 6\n",
			"ERROR test_a.py::test_three - ValueError: odd\n",
		)),
		[
			"error test_a.py:5 assert 3 == 4 [-]\nTestA.test_one[3]",
			"error test_a.py:9 ValueError: odd [-]\nERROR at setup of test_three",
			"error test_a.py test_two - assert 5 == 6 [-]",
		]
	);
}

#[test]
fn listed_test_nobody_told_is_counted() {
	assert_eq!(
		read(concat!(
			"thread 'it_adds' (7) panicked at src/lib.rs:9:9:\n",
			"no\n",
			"\n",
			"failures:\n",
			"    it_adds\n",
			"    it_ends\n",
		)),
		[
			"error src/lib.rs:9:9 thread 'it_adds' (7) panicked: no [-]",
			"+1 more in the log",
		]
	);
}
