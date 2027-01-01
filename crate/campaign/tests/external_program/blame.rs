use std::os::unix::fs::MetadataExt as _;

use serde_json::json;

use crate::checker::Bench;

const REFUSING: &str = "printf() { builtin printf \"${1/\\\"error\\\":null/\\\"error\\\":{\\\"message\\\":\\\"idle file\\\"\\}}\" \"${@:2}\"; }; passed=false";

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
fn a_checker_that_touches_a_file_does_damage_and_the_time_is_put_back() {
	let bench = Bench::new("touch -d @5 part/sum.sh");
	bench.blamed(14, 1, "damage: (part/sum.sh: time)");
	let metadata = bench.path("work/check/repo/part/sum.sh").metadata();
	assert_ne!(metadata.expect("gone").mtime(), 5);
}

#[test]
fn a_checker_that_changes_a_mode_does_damage() {
	Bench::new("chmod g-r part/sum.sh").blamed(14, 1, "damage: (part/sum.sh: mode)");
}

#[test]
fn a_checker_that_takes_the_right_to_write_stops_no_walk() {
	for (mode, wanted) in [
		(
			"0444",
			"damage: (part/sum.sh: mode; part/text.sh: mode; folder ./part: mode)",
		),
		(
			"0000",
			"damage: (part/sum.sh: content, mode; part/text.sh: content, mode; ",
		),
	] {
		let bench = Bench::new(&format!(
			"[[ -e $HOME/.cache/shut ]] || {{ touch \"$HOME/.cache/shut\"; chmod {mode} part/*.sh; chmod 0555 part; }}"
		));
		bench.blamed(14, 2, wanted);
		let record_list = bench.record_list("work");
		assert_eq!(record_list.len(), 3);
		assert_eq!(record_list[1]["damage"], json!([]));
		assert_eq!(
			record_list[1]["step"]["what"],
			"part/text.sh, line 2: `3` to `4`"
		);
	}
}

#[test]
fn a_difference_of_several_answers_is_told_once() {
	let bench = Bench::new("status=passed passed=true");
	bench.blamed(17, 1, "wrong pass: suite count of all (OK; in 4 answers; ");
	let last = &bench.record_list("work")[1];
	assert_eq!(last["difference"].as_array().map(Vec::len), Some(1));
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
fn a_refusal_that_a_forced_run_repeats_is_told_and_is_no_fault() {
	let bench = Bench::new(REFUSING);
	let walked = bench.walk("work", 1, &["--seed", "14"]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	let report = bench.campaign(&["report", "work"]);
	assert!(
		report
			.output
			.contains("refused with a reason: (idle file; the same with --force)"),
		"{report:?}"
	);
}

#[test]
fn a_refusal_of_several_answers_is_no_fault_either() {
	let bench = Bench::new(REFUSING);
	let walked = bench.walk("work", 6, &["--seed", "17"]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	let report = bench.campaign(&["report", "work"]);
	assert!(
		report
			.output
			.contains("refused with a reason: (idle file; in 6 answers; the same with --force)"),
		"{report:?}"
	);
}

#[test]
fn a_refusal_that_a_forced_run_does_not_repeat_is_a_false_ko() {
	let bench = Bench::new(&format!("if [[ $* != *--force* ]]; then {REFUSING}; fi"));
	bench.blamed(14, 1, "false KO: (idle file; with --force: OK)");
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
