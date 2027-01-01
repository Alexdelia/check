use serde_json::{Value, json};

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
fn a_ko_that_force_does_not_repeat_is_blamed_when_the_plain_command_never_fails() {
	let bench = Bench::new(
		"if [[ $* != *--force* && ! -e $HOME/.cache/shaky ]]; then touch \"$HOME/.cache/shaky\"; echo 'not ok 8 shaky one' >>\"$log\"; status=failed passed=false; fi",
	);
	let wanted = "false KO: suite shaky one (KO; not repeated by --force: OK)";
	bench.blamed(14, 0, wanted);
	let first = &bench.record_list("work")[0];
	assert_eq!(first["unsteady"][0], "shaky one");
	assert_eq!(first["flaky"][0], Value::Null);
}

#[test]
fn a_normal_run_that_fails_a_green_test_each_time_is_blamed_each_time() {
	let bench = Bench::new(
		"if [[ $* != *--force* && $passed == true ]]; then sed -i 's/^ok 7 sorted/not ok 7 sorted/' \"$log\"; status=failed passed=false; fi",
	);
	let wanted = "false KO: suite sorted (KO; not repeated by --force: OK)";
	bench.blamed(12, 2, wanted);
	let walked = bench.campaign(&["report", "work"]);
	assert!(walked.output.matches(wanted).count() > 1, "{walked:?}");
	assert!(!walked.output.contains("not steady"), "{walked:?}");
}

#[test]
fn a_ko_without_room_twice_is_never_excused_by_force() {
	let bench = Bench::new(
		"if [[ $* != *--force* && -e $HOME/.cache/begun ]]; then printf 'not ok 7 sorted\\nToo many open files\\n' >>\"$log\"; status=failed passed=false; fi; touch \"$HOME/.cache/begun\"",
	);
	assert_eq!(bench.walk("work", 0, &["--seed", "2"]).code, Some(0_i32));
	for name in ["flaky", "unsteady"] {
		bench.change_last_record(name, &json!(["sorted"]));
	}
	let walked = bench.walk("work", 1, &["--resume", "--seed", "2"]);
	assert_eq!(walked.code, Some(1_i32), "{walked:?}");
	let wanted = "false KO: suite sorted (KO twice, Too many open files";
	assert!(walked.output.contains(wanted), "{walked:?}");
}

#[test]
fn a_known_random_test_is_blamed_only_when_force_names_it_every_time() {
	for (last, code, wanted) in [
		(4_i32, 0_i32, "not steady: suite shaky one ("),
		(99_i32, 1_i32, "test blamed wrongly: suite shaky one ("),
	] {
		let bench = Bench::new(&format!(
			"echo >>\"$HOME/.cache/turn\"; turn=$(wc -l <\"$HOME/.cache/turn\"); if ((turn > 1 && turn <= {last})); then echo 'not ok 8 shaky one' >>\"$log\"; status=failed passed=false; fi"
		));
		assert_eq!(bench.walk("work", 0, &["--seed", "14"]).code, Some(0_i32));
		for name in ["flaky", "unsteady"] {
			bench.change_last_record(name, &json!(["shaky one"]));
		}
		let walked = bench.walk("work", 1, &["--resume", "--seed", "14"]);
		assert_eq!(walked.code, Some(code), "{walked:?}");
		assert!(walked.output.contains(wanted), "{wanted}: {walked:?}");
	}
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
	let repeated = bench.campaign(&["repeat", "work", "1"]);
	assert_eq!(repeated.code, Some(0_i32), "{repeated:?}");
	assert!(repeated.output.starts_with("seen again"), "{repeated:?}");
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
