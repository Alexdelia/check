use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::time::Duration;

use setting::Stage;
use shell::ShellError;
use workspace::{ShellState, Target};

use crate::test_support::bench::Bench;
use crate::test_support::outcome::{ready, run_list};

const FILE: &str = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.txt\"]\ninput = []\n";
const PROJECT: &str = "[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\"]\n";

#[test]
fn stored_failure_is_told_again_until_the_file_changes() {
	for (setting, failed, fixed) in [
		(
			FILE,
			"a failed a.txt failed b.txt",
			"a failed b.txt run a.txt: changed a.txt",
		),
		(PROJECT, "a failed project", "a run project: changed a.txt"),
	] {
		let bench = Bench::new(setting, &[("a.txt", "a"), ("b.txt", "b")]);
		bench.fail("a");
		assert_eq!(bench.outcome(), [failed]);
		bench.disk.write("a.txt", "2");
		assert_eq!(bench.outcome(), [fixed]);
	}
}

#[test]
fn stored_failure_still_names_what_it_reads() {
	for setting in [
		"[check.a]\ncommand = [\"x\"]\nfile = [\"*.txt\"]\ninput = [\"note\"]\n",
		"[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\", \"note\"]\n",
	] {
		let bench = Bench::new(setting, &[("a.txt", "a"), ("note", "n"), ("other", "o")]);
		let first = ready(&bench.plan(), "a").input_set.clone();
		assert!(first.contains(&PathBuf::from("note")), "{first:?}");
		bench.fail("a");
		let plan = bench.plan();
		let again = ready(&plan, "a");
		assert_eq!(again.run_list.len(), 0);
		assert_eq!(again.input_set, first);
		bench.disk.write("a.txt", "2");
		bench.pass();
		assert!(ready(&bench.plan(), "a").input_set.is_empty());
	}
}

#[test]
fn unreadable_cache_is_told_once_and_everything_runs() {
	let bench = Bench::new(
		&format!("{FILE}[check.b]\ncommand = [\"x\"]\ninput = [\"*.txt\"]\n"),
		&[("a.txt", "a")],
	);
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1", "b passed 1"]);
	let root = bench.store.store().root().to_path_buf();
	fs::set_permissions(&root, Permissions::from_mode(0o000)).unwrap();
	let outcome = bench.outcome();
	let warning_list = bench.plan().warning_list;
	fs::set_permissions(&root, Permissions::from_mode(0o700)).unwrap();
	assert_eq!(outcome, ["a run a.txt: new", "b run project: new"]);
	assert_eq!(
		warning_list,
		[format!(
			"cannot read the cache {root}: Permission denied (os error 13), everything runs",
			root = root.display()
		)]
	);
	assert_eq!(bench.outcome(), ["a passed 1", "b passed 1"]);
}

#[test]
fn forced_run_recalls_nothing() {
	let mut bench = Bench::new(FILE, &[("a.txt", "a")]);
	bench.option.force = true;
	assert_eq!(bench.outcome(), ["a run a.txt: new"]);
	bench.pass();
	assert_eq!(bench.outcome(), ["a run a.txt: forced"]);
}

#[test]
fn verdict_with_an_age_expires() {
	let mut bench = Bench::new(&format!("{PROJECT}cache = \"24h\"\n"), &[("a.txt", "a")]);
	bench.pass();
	bench.now = bench.now.checked_add(Duration::from_hours(22)).unwrap();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.now = bench.now.checked_add(Duration::from_hours(2)).unwrap();
	assert_eq!(bench.outcome(), ["a run project: expired"]);
	assert_eq!(
		ready(&bench.plan(), "a").age_limit,
		Some(Duration::from_hours(24))
	);
}

#[test]
fn verdict_that_is_never_stored_says_so() {
	let bench = Bench::new(&format!("{PROJECT}cache = false\n"), &[("a.txt", "a")]);
	bench.pass();
	assert_eq!(bench.outcome(), ["a run project: no stored result"]);
}

#[test]
fn run_that_failed_without_a_stored_verdict_is_told() {
	let bench = Bench::new(PROJECT, &[("a.txt", "a")]);
	let plan = bench.plan();
	let planned = ready(&plan, "a");
	bench
		.store
		.keep_run(&planned.work, &planned.record, bench.now)
		.unwrap();
	assert_eq!(bench.outcome(), ["a run project: failed before"]);
}

#[test]
fn binary_file_is_not_given_to_a_tool_that_reads_text() {
	let bench = Bench::new("preset = [\"typos\"]\n", &[("a.txt", "a")]);
	bench.disk.write_byte_list(b"b.bin", b"a\0b");
	let plan = bench.plan();
	assert_eq!(run_list(&plan, "typos"), ["a.txt", "check.toml"]);
	let planned = ready(&plan, "typos");
	assert_eq!(planned.passed_list.len(), 1);
	assert_eq!(planned.binary_list.len(), 1);
	assert!(!planned.input_set.contains(&PathBuf::from("b.bin")));

	bench.disk.write_byte_list(b"b.bin", b"text now");
	assert_eq!(
		run_list(&bench.plan(), "typos"),
		["a.txt", "b.bin", "check.toml"]
	);
}

#[test]
fn strange_names_keep_their_own_verdict() {
	let bench = Bench::new(FILE, &[]);
	let name_list: [&[u8]; 6] = [
		b"-lead.txt",
		b"a b.txt",
		b"\xff.txt",
		b"\\xff.txt",
		b"new\nline.txt",
		b"{root}.txt",
	];
	for name in name_list {
		bench.disk.write_byte_list(name, b"same");
	}
	assert_eq!(run_list(&bench.plan(), "a").len(), name_list.len());
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 6"]);
	bench.disk.write_byte_list(b"\xff.txt", b"2");
	assert_eq!(
		bench.outcome(),
		["a passed 5 run \\xff.txt: changed \\xff.txt"]
	);
}

#[test]
fn chosen_checks_follow_stage_name_and_network() {
	let setting = "[check.c]\ncommand = [\"x\"]\nstage = \"commit\"\n[check.m]\ncommand = [\"x\"]\nstage = \"manual\"\n[check.n]\ncommand = [\"x\"]\nnetwork = true\n[check.w]\npreset = \"commit-message\"\n";
	let mut bench = Bench::new(setting, &[]);
	bench.option.stage = Stage::Commit;
	assert_eq!(bench.outcome(), ["c run project: new"]);
	bench.option.stage = Stage::Push;
	bench.option.offline = true;
	bench.option.skip_list = vec!["c".to_owned()];
	assert_eq!(bench.outcome(), ["c skipped Skipped", "n skipped Offline"]);
	bench.option.name_list = vec!["w".to_owned(), "m".to_owned()];
	assert_eq!(bench.outcome(), ["m run project: new", "w skipped NoFile"]);
	for list in [["c", "typo"], ["typo", "c"]] {
		bench.option.name_list = list.map(str::to_owned).to_vec();
		assert_eq!(
			bench.try_plan().unwrap_err().to_string(),
			"no check is named 'typo'"
		);
	}
	bench.option.name_list.clear();
	bench.option.skip_list = vec!["typo".to_owned()];
	drop(bench.try_plan().unwrap_err());
}

#[test]
fn message_is_judged_by_its_own_checks_only() {
	let mut bench = Bench::new(
		"preset = [\"commit-message\"]\n[check.c]\ncommand = [\"x\"]\n",
		&[],
	);
	bench.disk.write("../message", "feat: a\n");
	bench.target = Target::Message(PathBuf::from("../message"));
	let run = bench.outcome();
	assert_eq!(run.len(), 1);
	assert!(run[0].starts_with("commit-message run "), "{run:?}");
	let plan = bench.plan();
	let listing = bench.listing();
	let key_list = plan.check_list[0].key_list(&bench.view(&listing)).unwrap();
	assert_eq!(
		key_list,
		[Some(ready(&plan, "commit-message").run_list[0].key)]
	);
	bench.pass();
	assert_eq!(bench.outcome(), ["commit-message passed 1"]);
	bench.disk.write("../message", "wrong\n");
	assert!(bench.outcome()[0].starts_with("commit-message run "));
	bench.option.name_list = vec!["c".to_owned()];
	assert_eq!(bench.outcome(), ["c skipped NoFile"]);
	bench.disk.remove("../message");
	bench.option.name_list.clear();
	let error = bench.try_plan().unwrap_err().to_string();
	assert!(error.contains("message"), "{error}");
}

#[test]
fn check_that_cannot_start_is_blocked_only_when_it_has_work() {
	let setting = "preset = [\"no-node\"]\n[check.a]\ncommand = [\"dx/x.sh\"]\ninput = [\"*.txt\"]\n[check.b]\ncommand = [\"{file}\"]\nfile = [\"*.run\"]\ninput = []\n";
	let mut bench = Bench::new(
		setting,
		&[("a.txt", "a"), ("package.json", ""), ("t.run", "")],
	);
	bench.option.name_list = vec!["a".to_owned(), "b".to_owned()];
	bench.environment.missing_list = vec!["{file}".to_owned()];
	assert_eq!(
		bench.outcome(),
		["a blocked MissingFile(\"dx/x.sh\")", "b run t.run: new"]
	);
	bench.environment.missing_list = vec!["tool".to_owned()];
	assert_eq!(bench.outcome()[0], "a blocked MissingProgram([\"tool\"])");
	bench.as_base();
	assert_eq!(bench.outcome()[0], "a skipped Untouched");

	bench.base = None;
	bench.environment.missing_list.clear();
	bench.option.name_list.clear();
	bench.shell = ShellState::Failed(ShellError {
		message: "broken".to_owned(),
		output: String::new(),
		place: None,
	});
	let outcome = bench.outcome();
	assert!(outcome[0].starts_with("no-node run "), "{outcome:?}");
	assert_eq!(outcome[1..], ["a blocked Shell", "b blocked Shell"]);
}

#[test]
fn glob_that_matches_nothing_is_told_with_its_line() {
	let setting = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.txt\", \"b/*.scad\"]\ninput = [\"note\", \"gone\"]\n";
	let mut bench = Bench::new(setting, &[("a.txt", "a")]);
	bench.ignore("note", "n");
	assert_eq!(
		bench.plan().warning_list,
		[
			"check.toml:3: check.a: 'b/*.scad' matches no file",
			"check.toml:4: check.a: 'gone' matches no file"
		]
	);
}

#[test]
fn name_that_matches_nothing_beside_one_that_does_is_no_warning() {
	let setting = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.sh\", \"*.zsh\", \".bashrc\", \"b/*.sh\"]\ninput = []\n";
	let bench = Bench::new(setting, &[("a.sh", "a")]);
	assert_eq!(
		bench.plan().warning_list,
		["check.toml:3: check.a: 'b/*.sh' matches no file"]
	);
	let other = Bench::new(setting, &[("b.txt", "a")]);
	assert_eq!(
		other.plan().warning_list,
		[
			"check.toml:3: check.a: '*.sh', '*.zsh' and 1 more match no file",
			"check.toml:3: check.a: 'b/*.sh' matches no file"
		]
	);
}
