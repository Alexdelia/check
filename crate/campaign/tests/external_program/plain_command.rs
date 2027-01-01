use crate::checker::Bench;

const ALWAYS_OK: &str = "status=passed passed=true";
const LAST_LINE: &str = "exit \"$red\"";
const OLD_KO: &str = "if [[ $* != *--force* ]]; then if [[ $passed == true && -e $HOME/.cache/red.log ]]; then cp \"$HOME/.cache/red.log\" \"$log\"; status=failed passed=false; STORED elif [[ $passed == false ]]; then cp \"$log\" \"$HOME/.cache/red.log\"; status=passed passed=true; fi; fi";
const STORED: &str =
	"printf() { builtin printf \"${1/\\\"cached\\\":false/\\\"cached\\\":true}\" \"${@:2}\"; };";

#[test]
fn a_test_the_plain_command_fails_at_random_later_is_not_blamed() {
	for (more, wanted) in [
		("", "not steady: suite shaky one ("),
		(STORED, "plain command flaky: suite shaky one ("),
	] {
		let bench = Bench::new(&format!(
			"if [[ ! -e $HOME/.cache/shaky ]]; then touch \"$HOME/.cache/shaky\"; echo 'not ok 8 shaky one' >>\"$log\"; status=failed passed=false; {more} fi"
		));
		bench.changed(
			"project/suite.sh",
			LAST_LINE,
			"if [[ $HOME == */truth/home ]]; then\n\tmkdir -p \"$HOME/.cache\"\n\techo >>\"$HOME/.cache/turn\"\n\t[[ $(wc -l <\"$HOME/.cache/turn\") != 5 ]] || { echo 'not ok 8 shaky one'; red=1; }\nfi\nexit \"$red\"",
		);
		let walked = bench.walk("work", 0, &[]);
		assert_eq!(walked.code, Some(0_i32), "{walked:?}");
		assert!(walked.output.contains(wanted), "{wanted}: {walked:?}");
		assert_eq!(bench.record_list("work")[0]["flaky"][0], "shaky one");
	}
}

#[test]
fn an_odd_run_in_the_fresh_folder_excuses_no_later_answer() {
	for (odd, wanted) in [
		(
			"exit 127",
			"plain command broken: suite count of all (exit 127",
		),
		("exit 0", "plain command stale: suite count of all ("),
	] {
		let bench = Bench::new(&OLD_KO.replace("STORED", STORED));
		bench.changed(
			"project/suite.sh",
			"red=0\n",
			&format!("red=0\nif [[ $HOME == */fresh/home && ! -e $HOME/../../odd ]]; then\n\ttouch \"$HOME/../../odd\"\n\techo 'ok 1 all'\n\t{odd}\nfi\n"),
		);
		let walked = bench.walk("work", 2, &["--seed", "14"]);
		assert_eq!(walked.code, Some(1_i32), "{walked:?}");
		for text in [wanted, "false KO: suite count of all (KO, stored"] {
			assert!(walked.output.contains(text), "{text}: {walked:?}");
		}
	}
}

#[test]
fn a_text_about_the_machine_beside_named_tests_excuses_no_ok() {
	let bench = Bench::new(ALWAYS_OK);
	bench.changed(
		"project/suite.sh",
		LAST_LINE,
		"[[ $red == 0 ]] || echo '# expected: No space left on device'\nexit \"$red\"",
	);
	bench.blamed(14, 1, "wrong pass: suite count of all (");
}

#[test]
fn ok_for_a_plain_command_that_never_ends_is_blamed() {
	let bench = Bench::new(ALWAYS_OK);
	bench.changed(
		"project/suite.sh",
		"red=0\n",
		"red=0\n[[ $count == 3 || $HOME == */check/home ]] || exit 124\n",
	);
	bench.blamed(
		14,
		1,
		"OK where the plain command never ends: suite (OK; with --force: OK)",
	);
}

#[test]
fn failing_tests_without_a_name_are_red_all_the_same() {
	for (checker, code, wanted) in [
		(ALWAYS_OK, 1_i32, "wrong pass: suite ("),
		(
			":",
			0_i32,
			"plain command broken: suite (2 failing tests, 0 of them can be read",
		),
	] {
		let bench = Bench::new(checker);
		bench.changed("plan.toml", "\"bats\"", "\"nextest\"");
		bench.changed(
			"project/suite.sh",
			LAST_LINE,
			"[[ $red == 0 ]] || echo 'Summary [ 0.1s] 2 tests run: 0 passed, 2 failed'\nexit \"$red\"",
		);
		let walked = bench.walk("work", 1, &["--seed", "14"]);
		assert_eq!(walked.code, Some(code), "{walked:?}");
		assert!(walked.output.contains(wanted), "{wanted}: {walked:?}");
	}
}
