use std::fs::{self, OpenOptions};
use std::io::Write as _;

use serde_json::Value;

use crate::checker::Bench;

fn step_list(bench: &Bench, work: &str) -> Vec<Value> {
	bench
		.record_list(work)
		.iter()
		.map(|record| record["step"].clone())
		.collect()
}

#[test]
fn the_same_seed_is_the_same_walk_whatever_the_checker_says() {
	let honest = Bench::new(":");
	let liar = Bench::new("status=passed passed=true");
	assert_eq!(honest.walk("work", 2, &["--seed", "14"]).code, Some(0_i32));
	assert_eq!(liar.walk("work", 2, &["--seed", "14"]).code, Some(1_i32));
	let known = step_list(&honest, "work");
	assert_eq!(known.len(), 3);
	assert_eq!(known, step_list(&liar, "work"));
}

#[test]
fn a_cut_walk_goes_on_as_if_it_was_never_cut() {
	let bench = Bench::new(":");
	assert_eq!(bench.walk("whole", 2, &["--seed", "12"]).code, Some(0_i32));
	assert_eq!(bench.walk("cut", 1, &["--seed", "12"]).code, Some(0_i32));
	let path = bench.path("cut/step.jsonl");
	let known = fs::read(&path).expect("no walk");
	OpenOptions::new()
		.append(true)
		.open(&path)
		.and_then(|mut file| file.write_all(&known[..50]))
		.expect("not written");
	let resumed = bench.walk("cut", 2, &["--resume", "--seed", "12"]);
	assert_eq!(resumed.code, Some(0_i32), "{resumed:?}");
	assert_eq!(step_list(&bench, "whole"), step_list(&bench, "cut"));
	let truth = |work: &str| -> Vec<Value> {
		bench
			.record_list(work)
			.iter()
			.map(|record| record["truth"]["suite"]["failed"].clone())
			.collect()
	};
	assert_eq!(truth("whole"), truth("cut"));
}

#[test]
fn a_folder_holds_1_walk() {
	let bench = Bench::new(":");
	assert_eq!(bench.walk("work", 0, &[]).code, Some(0_i32));
	let refused = bench.walk("work", 1, &[]);
	assert_eq!(refused.code, Some(64_i32), "{refused:?}");
	assert!(refused.error.contains("--resume"), "{refused:?}");
	let other = bench.walk("work", 1, &["--resume", "--seed", "2"]);
	assert_eq!(other.code, Some(64_i32), "{other:?}");
	let same = bench.walk("work", 0, &["--resume"]);
	assert_eq!(same.code, Some(0_i32), "{same:?}");
}

#[test]
fn a_plan_without_a_setting_takes_what_init_writes() {
	let bench = Bench::new(":");
	let path = bench.path("plan.toml");
	let plan = fs::read_to_string(&path).expect("no plan");
	fs::write(&path, plan.replace("setting = \"unused\"\n", "")).expect("not written");
	let walked = bench.walk("work", 0, &[]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	let setting = fs::read_to_string(bench.path("work/check/repo/check.toml"));
	assert_eq!(setting.expect("no setting"), "written by init\n");
}

#[test]
fn a_project_that_is_red_before_any_edit_is_refused() {
	let bench = Bench::new(":");
	fs::write(bench.path("project/part/text.sh"), "count=4\n").expect("not written");
	let walked = bench.walk("work", 3, &[]);
	assert_eq!(walked.code, Some(78_i32), "{walked:?}");
	assert!(
		walked.error.contains(": count of all, greeting text"),
		"{walked:?}"
	);
}

#[test]
fn a_plain_command_that_found_no_room_once_is_asked_again() {
	let bench = Bench::new(":");
	let suite = bench.path("project/suite.sh");
	let text = fs::read_to_string(&suite).expect("no suite");
	let crowded = "\
if [[ $HOME == */truth/home && ! -e $HOME/.cache/crowded ]]; then
	mkdir -p \"$HOME/.cache\"
	touch \"$HOME/.cache/crowded\"
	echo 'fork: Resource temporarily unavailable'
	exit 1
fi
";
	fs::write(&suite, [crowded, &text].concat()).expect("not written");
	let walked = bench.walk("work", 0, &[]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	assert!(!walked.output.contains("broken"), "{walked:?}");
}

#[test]
fn a_plain_command_without_room_is_no_verdict() {
	let bench = Bench::new("status=passed passed=true");
	bench.changed("plan.toml", "\"bats\"", "\"exit\"");
	let suite = bench.path("project/suite.sh");
	let text = fs::read_to_string(&suite).expect("no suite");
	let crowded = "[[ $red == 0 ]] || echo 'write: No space left on device'\nexit \"$red\"";
	fs::write(&suite, text.replace("exit \"$red\"", crowded)).expect("not written");
	let walked = bench.walk("work", 1, &["--seed", "14"]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	assert!(
		walked
			.output
			.contains("plain command broken: suite (No space left on device)"),
		"{walked:?}"
	);
}

#[test]
fn a_walk_goes_on_with_the_same_build_only() {
	let bench = Bench::new("status=passed passed=true");
	assert_eq!(bench.walk("work", 1, &["--seed", "14"]).code, Some(1_i32));
	let repeated = bench.campaign(&["repeat", "work", "1"]);
	assert_eq!(repeated.code, Some(0_i32), "{repeated:?}");
	let known = bench.campaign(&["report", "work"]).output;
	let check = bench.path("check");
	let text = fs::read_to_string(&check).expect("no checker");
	fs::write(&check, text.replace("status=passed passed=true", ":")).expect("not written");
	let resumed = bench.walk("work", 2, &["--resume", "--seed", "14"]);
	assert_eq!(resumed.code, Some(64_i32), "{resumed:?}");
	let repaired = bench.campaign(&["repeat", "work", "1"]);
	assert_eq!(repaired.code, Some(1_i32), "{repaired:?}");
	assert!(
		repaired.output.contains("not seen again in 1 tries"),
		"{repaired:?}"
	);
	assert_eq!(bench.campaign(&["report", "work"]).output, known);
}

#[test]
fn another_build_is_asked_for_a_known_difference() {
	let bench = Bench::new("status=passed passed=true");
	assert_eq!(bench.walk("work", 1, &["--seed", "14"]).code, Some(1_i32));
	let honest = Bench::new(":");
	let program = honest.path("check");
	let repaired = bench.campaign(&[
		"repeat",
		"work",
		"1",
		"--check",
		&program.display().to_string(),
	]);
	assert_eq!(repaired.code, Some(1_i32), "{repaired:?}");
	assert!(repaired.output.contains("not seen again"), "{repaired:?}");
}
