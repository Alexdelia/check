use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use assert_cmd::Command;
use serde_json::{Value, json};

use crate::checker::{Bench, written};

fn status(bench: &Bench) -> String {
	let output = Command::new("git")
		.args(["status", "--porcelain"])
		.current_dir(bench.path("work/check/repo"))
		.env("GIT_CONFIG_GLOBAL", "/dev/null")
		.env("GIT_CONFIG_NOSYSTEM", "1")
		.output()
		.expect("no git");
	String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_wrong_pass_outlives_a_walk_killed_after_the_forced_run() {
	let bench = Bench::new(
		"if [[ $* == *--force* && ! -e $HOME/.cache/healed ]]; then touch \"$HOME/.cache/healed\"; read -r _ _ _ walk _ </proc/$PPID/stat; [[ $(</proc/$walk/comm) != campaign ]] || kill -KILL \"$walk\"; elif [[ ! -e $HOME/.cache/healed ]]; then status=passed passed=true; fi",
	);
	let killed = bench.walk("work", 1, &["--seed", "14"]);
	assert_eq!(killed.code, None, "{killed:?}");
	assert_eq!(bench.record_list("work").len(), 1);
	let resumed = bench.walk("work", 1, &["--resume", "--seed", "14"]);
	assert!(resumed.output.contains("wrong pass: suite "), "{resumed:?}");
}

#[test]
fn a_visit_brings_a_staged_removal_and_its_new_file_back() {
	let bench = Bench::new(":");
	assert_eq!(bench.walk("work", 0, &[]).code, Some(0_i32));
	let text = fs::read_to_string(bench.path("work/walk.json")).expect("no head");
	let head: Value = serde_json::from_str(&text).expect("not read");
	let commit = head["project"]["commit_list"][0].clone();
	let path = "part/text.sh";
	bench.add_step(
		1,
		&json!({ "kind": "remove", "change_list": [{ "remove": path }, { "stage": [path] }] }),
	);
	let content = written(path, "count=3\n");
	bench.add_step(2, &json!({ "kind": "add", "change_list": [content] }));
	bench.add_step(
		3,
		&json!({ "kind": "visit", "change_list": [{ "visit": commit }] }),
	);
	let resumed = bench.walk("work", 3, &["--resume"]);
	assert_eq!(resumed.code, Some(0_i32), "{resumed:?}");
	assert_eq!(status(&bench), format!("D  {path}\n?? {path}\n"));
	let kept = fs::read_to_string(bench.path("work/check/repo").join(path));
	assert_eq!(kept.expect("gone"), "count=3\n");
}

#[test]
fn a_lock_in_the_folder_of_the_plain_commands_stops_no_walk() {
	let bench = Bench::new(":");
	assert_eq!(bench.walk("work", 0, &[]).code, Some(0_i32));
	let add = written("part/new.sh", "a=1\n");
	bench.add_step(
		1,
		&json!({ "kind": "add", "change_list": [add, { "stage": ["part/new.sh"] }] }),
	);
	bench.write("work/truth/repo/.git/index.lock", "");
	let resumed = bench.walk("work", 2, &["--resume"]);
	assert_eq!(resumed.code, Some(0_i32), "{resumed:?}");
}

#[test]
fn only_a_question_asked_once_counts_in_the_times() {
	let bench = Bench::new(":");
	assert_eq!(bench.walk("work", 0, &[]).code, Some(0_i32));
	for (number, wall_ms, more) in [
		(1, 700_u64, json!({})),
		(2, 9, json!({ "disturbance": "again" })),
		(3, 9, json!({ "question": "touched" })),
	] {
		bench.add_step(number, &more);
		let mut answer = bench.record_list("work")[0]["answer"].clone();
		answer["wall_ms"] = json!(wall_ms);
		bench.change_last_record("answer", &answer);
	}
	let report = bench.campaign(&["report", "work"]);
	assert!(report.output.contains("| 700 / 700 |"), "{report:?}");
	assert!(
		report
			.output
			.contains("times and tests: 1 steps, asked once"),
		"{report:?}"
	);
}

#[test]
fn code_of_somebody_else_is_not_started_outside_of_the_sandbox() {
	let bench = Bench::new(":");
	bench.changed("plan.toml", "image = \"none\"", "image = \"python\"");
	let refused = bench.walk("work", 0, &[]);
	assert_eq!(refused.code, Some(64_i32), "{refused:?}");
	assert!(
		refused.error.contains("CAMPAIGN_SANDBOX=python"),
		"{refused:?}"
	);
	assert!(!bench.path("work").exists());
}

#[test]
fn a_walk_cut_while_its_files_are_read_only_goes_on() {
	let bench = Bench::new(":");
	assert_eq!(bench.walk("work", 0, &["--seed", "14"]).code, Some(0_i32));
	let folder = bench.path("work/check/repo/part");
	for (path, mode) in [(folder.join("text.sh"), 0o444), (folder, 0o555)] {
		fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("not changed");
	}
	let resumed = bench.walk("work", 1, &["--resume", "--seed", "14"]);
	assert_eq!(resumed.code, Some(0_i32), "{resumed:?}");
	assert!(
		resumed.output.contains("1 mutant: part/text.sh"),
		"{resumed:?}"
	);
}
