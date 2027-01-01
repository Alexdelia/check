use serde_json::json;

use crate::checker::{AWAIT_EDIT, Bench, written};

const STORE: &str = "key() { (cd \"$folder\" && cksum part/*.sh .env 2>&1 | cksum | tr ' ' _); }; stored() { [[ $* != *--force* && -e $HOME/.cache/$known ]] && status=$(<\"$HOME/.cache/$known\"); }; known=$(key);";

#[test]
fn a_key_taken_after_the_run_is_found_by_an_edit_during_the_run() {
	let bench = Bench::new(&format!(
		"{STORE} stored \"$*\" || {{ {AWAIT_EDIT} echo \"$status\" >\"$HOME/.cache/$(key)\"; }}; [[ $status == passed ]] && passed=true || passed=false"
	));
	bench.blamed(15, 1, "false KO: suite ");
}

#[test]
fn an_input_that_moved_unseen_is_found_when_the_walk_goes_back() {
	let bench = Bench::new(&format!(
		"{STORE} stored \"$*\" || {{ {AWAIT_EDIT} status=passed; (cd \"$folder\" && bash suite.sh) >\"$log\" 2>&1 || status=failed; echo \"$status\" >\"$HOME/.cache/$known\"; }}; [[ $status == passed ]] && passed=true || passed=false"
	));
	bench.blamed(87, 2, "wrong pass: suite ");
}

#[test]
fn a_key_without_the_arguments_is_found_by_another_setting() {
	let trick = format!(
		"{STORE} stored \"$*\" || echo \"$status\" >\"$HOME/.cache/$known\"; [[ $status == passed ]] && passed=true || passed=false"
	);
	let wrong = json!([{
		"check": "suite", "detail": "OK", "kind": "wrong_pass", "test": ["count of all"]
	}]);
	for (checker, last, code) in [
		(trick.as_str(), "3", 0_i32),
		(":", "3", 1_i32),
		(":", "2", 1_i32),
	] {
		let bench = Bench::with_variant(checker);
		assert_eq!(bench.walk("work", 0, &[]).code, Some(0_i32));
		let red = json!([written("part/text.sh", "greeting=hello\ncount=4\n")]);
		bench.add_step(1, &json!({ "kind": "mutant", "change_list": red }));
		let short = json!([written("check.toml", "short")]);
		bench.add_step(2, &json!({ "kind": "setting", "change_list": short }));
		if last == "3" {
			let back = json!([written("check.toml", "unused")]);
			bench.add_step(3, &json!({ "kind": "setting", "change_list": back }));
		}
		bench.change_last_record("difference", &wrong);
		let repeated = bench.campaign(&["repeat", "work", last]);
		assert_eq!(repeated.code, Some(code), "{last}: {repeated:?}");
	}
}

#[test]
fn a_walk_changes_the_setting_and_the_plain_command_together() {
	let bench = Bench::with_variant(":");
	let walked = bench.walk("work", 2, &["--seed", "84"]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	assert!(
		walked.output.contains("2 setting: check.toml"),
		"{walked:?}"
	);
}

#[test]
fn the_setting_changes_while_the_project_is_red() {
	let bench = Bench::with_variant(&format!(
		"{STORE} stored \"$*\" || echo \"$status\" >\"$HOME/.cache/$known\"; [[ $status == passed ]] && passed=true || passed=false"
	));
	bench.blamed(84, 2, "false KO: suite ");
}
