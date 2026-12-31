use crate::checker::Bench;

#[test]
fn a_checker_that_always_says_ok_is_wrong_and_the_step_repeats_it() {
	let bench = Bench::new("status=passed passed=true");
	bench.blamed(14, 1, "wrong pass: suite ");
	let record_list = bench.record_list("work");
	let step = record_list
		.iter()
		.find(|record| record["difference"][0]["kind"] == "wrong_pass")
		.map(|record| record["step"]["number"].to_string())
		.expect("no wrong pass");
	let repeated = bench.campaign(&["repeat", "work", &step]);
	assert_eq!(repeated.code, Some(0_i32), "{repeated:?}");
	assert!(
		repeated
			.output
			.starts_with("seen again with 1 of the steps"),
		"{repeated:?}"
	);
}

#[test]
fn a_checker_that_forgets_a_test_is_told_which() {
	let bench = Bench::new("sed -i '0,/^not ok/{/^not ok/d}' \"$log\"");
	bench.blamed(14, 1, "test not named: suite count of all ");
}

#[test]
fn a_checker_that_repeats_its_last_answer_is_wrong() {
	let bench = Bench::new(
		"if [[ -e $HOME/.cache/first && $* != *--force* ]]; then cat \"$HOME/.cache/first\"; exit 0; fi; touch \"$HOME/.cache/first\"; printf %s \"$(cat \"$last\" 2>/dev/null)\" >/dev/null; trap 'cp \"$last\" \"$HOME/.cache/first\"' EXIT",
	);
	bench.blamed(14, 1, "with --force: KO");
}

#[test]
fn a_checker_that_touches_a_file_does_damage() {
	Bench::new("touch part/sum.sh").blamed(14, 1, "damage: (part/sum.sh: time)");
}

#[test]
fn a_checker_that_changes_a_mode_does_damage() {
	Bench::new("chmod g-r part/sum.sh").blamed(14, 1, "damage: (part/sum.sh: mode)");
}

#[test]
fn a_checker_that_leaves_a_file_in_the_home_does_damage() {
	Bench::new("mktemp \"$HOME/leftover.XXXXXX\" >/dev/null").blamed(
		14,
		1,
		"damage: (home: leftover.",
	);
}

#[test]
fn a_checker_that_hangs_gives_no_answer() {
	let bench = Bench::with_limit("exec sleep 60", 1);
	bench.blamed(14, 1, "no answer: (no answer in time)");
}

#[test]
fn a_checker_that_blames_a_green_suite_is_told() {
	let bench = Bench::new("status=failed passed=false");
	bench.blamed(14, 1, "false KO: suite (KO; with --force: KO)");
}

#[test]
fn a_check_the_plan_does_not_know_is_told_by_name() {
	let bench = Bench::new(
		"printf() { builtin printf \"${1/\\\"name\\\":\\\"suite\\\"/\\\"name\\\":\\\"style\\\"}\" \"${@:2}\"; }",
	);
	bench.blamed(14, 1, "no plain command: style (KO)");
	let report = bench.campaign(&["report", "work"]);
	assert!(
		report
			.output
			.contains("no plain command for: style\nnot in any answer of `check`: suite\n"),
		"{report:?}"
	);
}
