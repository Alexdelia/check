use crate::checker::Bench;

const ALWAYS_OK: &str = "status=passed passed=true";

#[test]
fn a_ko_without_room_that_goes_away_is_told_as_such() {
	let bench = Bench::new(
		"if [[ ! -e $HOME/.cache/full ]]; then touch \"$HOME/.cache/full\"; echo 'check: Too many open files' >\"$log\"; status=failed passed=false; fi",
	);
	bench.blamed(
		14,
		0,
		"no room: suite (Too many open files; OK when asked again)",
	);
}

#[test]
fn a_ko_without_room_that_stays_is_a_false_ko() {
	let bench =
		Bench::new("echo 'check: Too many open files' >\"$log\"; status=failed passed=false");
	bench.blamed(14, 0, "false KO: suite (KO twice, Too many open files");
}

#[test]
fn a_test_that_failed_once_under_check_is_not_steady() {
	let bench = Bench::new(
		"if [[ $* != *--force* && ! -e $HOME/.cache/shaky ]]; then touch \"$HOME/.cache/shaky\"; echo 'not ok 8 shaky one' >>\"$log\"; status=failed passed=false; fi",
	);
	let walked = bench.walk("work", 0, &[]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	assert!(
		walked.output.contains("not steady: suite shaky one ("),
		"{walked:?}"
	);
	assert_eq!(bench.record_list("work")[0]["unsteady"][0], "shaky one");
}

#[test]
fn failing_tests_with_a_new_name_each_time_hide_no_wrong_pass() {
	let bench = Bench::new(ALWAYS_OK);
	bench.changed(
		"project/suite.sh",
		"\"not ok $number $1\"",
		"\"not ok $number $1 $RANDOM\"",
	);
	bench.blamed(14, 1, "wrong pass: suite ");
}

#[test]
fn a_step_from_nothing_proves_a_wrong_pass_that_an_old_cache_hides() {
	let bench = Bench::new(ALWAYS_OK);
	bench.changed(
		"project/suite.sh",
		"red=0\n",
		"red=0\nif [[ $HOME == */truth/home ]]; then\n\t[[ ! -e $HOME/.cache/green ]] || exec cat \"$HOME/.cache/green\"\n\tmkdir -p \"$HOME/.cache\"\n\techo 'ok 1 kept' >\"$HOME/.cache/green\"\nfi\n",
	);
	let walked = bench.walk("work", 1, &["--seed", "14", "--from-nothing", "1"]);
	assert_eq!(walked.code, Some(1_i32), "{walked:?}");
	for wanted in ["wrong pass: suite ", "plain command stale: suite "] {
		assert!(walked.output.contains(wanted), "{wanted}: {walked:?}");
	}
}

#[test]
fn fewer_names_than_failing_tests_is_no_verdict() {
	let bench = Bench::new(ALWAYS_OK);
	bench.changed("plan.toml", "\"bats\"", "\"nextest\"");
	bench.changed(
		"project/suite.sh",
		"exit \"$red\"",
		"[[ $red == 0 ]] || echo 'Summary [ 0.1s] 2 tests run: 0 passed, 2 failed'\nexit \"$red\"",
	);
	let walked = bench.walk("work", 1, &["--seed", "14"]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	assert!(
		walked
			.output
			.contains("plain command broken: suite (2 failing tests, 0 of them can be read"),
		"{walked:?}"
	);
}

#[test]
fn a_refresh_that_fails_twice_is_told() {
	let bench = Bench::new(":");
	bench.changed("plan.toml", "limit", "refresh = [[\"false\"]]\nlimit");
	let walked = bench.walk("work", 0, &[]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	assert!(
		walked
			.output
			.contains("plain command broken: (`false` failed twice in "),
		"{walked:?}"
	);
}
