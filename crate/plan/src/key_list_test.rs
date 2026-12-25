use std::path::PathBuf;

use once::Key;

use crate::Plan;
use crate::test_support::bench::Bench;
use crate::test_support::outcome::{planned, ready};

const FILE: &str = "[check.a]\ncommand = [\"x\", \"dx/a.toml\"]\nfile = [\"*.txt\"]\ninput = [\"*.dic\", \"note\"]\n";
const PROJECT: &str =
	"[check.a]\ncommand = [\"x\", \"dx/a.toml\"]\ninput = [\"*.txt\", \"note\"]\n";
const TYPOS: &str = "[check.a]\npreset = \"typos\"\n";

type Change = fn(&mut Bench);

fn path_list(bench: &Bench) -> Vec<String> {
	ready(&bench.plan(), "a")
		.input_set
		.iter()
		.map(|path| path.display().to_string())
		.collect()
}

fn run_key_list(plan: &Plan) -> Vec<Option<Key>> {
	ready(plan, "a")
		.run_list
		.iter()
		.map(|unit| Some(unit.key))
		.collect()
}

fn view_key_list(plan: &Plan, bench: &Bench) -> Vec<Option<Key>> {
	let listing = bench.listing();
	planned(plan, "a").key_list(&bench.view(&listing)).unwrap()
}

fn bench_of(setting: &str) -> Bench {
	let mut bench = Bench::new(
		setting,
		&[("a.txt", "a"), ("b/b.txt", "b"), ("dx/a.toml", "a")],
	);
	bench.ignore("note", "n");
	bench
}

#[test]
fn same_files_give_the_same_keys() {
	for setting in [FILE, PROJECT, TYPOS] {
		let bench = bench_of(setting);
		let plan = bench.plan();
		assert_eq!(view_key_list(&plan, &bench), run_key_list(&plan));
	}
}

#[test]
fn every_change_that_enters_a_key_is_seen() {
	let change_list: [(&str, Change); 9] = [
		(FILE, |bench| bench.disk.write("dx/a.toml", "2")),
		(FILE, |bench| bench.disk.write("new.dic", "")),
		(FILE, |bench| bench.disk.write("note", "2")),
		(PROJECT, |bench| bench.disk.write("new.txt", "")),
		(PROJECT, |bench| bench.disk.mode("a.txt", 0o755)),
		(PROJECT, |bench| bench.untrack("a.txt")),
		(TYPOS, |bench| bench.disk.write("b/typos.toml", "")),
		(TYPOS, |bench| bench.ignore("typos.toml", "")),
		(TYPOS, |bench| bench.disk.write("../typos.toml", "")),
	];
	for (number, (setting, change)) in change_list.into_iter().enumerate() {
		let mut bench = bench_of(setting);
		let plan = bench.plan();
		change(&mut bench);
		let moved = view_key_list(&plan, &bench)
			.into_iter()
			.zip(run_key_list(&plan))
			.all(|(now, before)| now != before);
		assert!(moved, "change {number}");
	}
}

#[test]
fn program_of_the_project_is_seen_by_its_content() {
	let mut bench = Bench::new(FILE, &[("a.txt", ""), ("dx/run.sh", "1")]);
	bench.environment.project_program_list = vec![PathBuf::from("dx/run.sh")];
	let plan = bench.plan();
	assert_eq!(view_key_list(&plan, &bench), run_key_list(&plan));
	bench.disk.write("dx/run.sh", "2");
	assert_ne!(view_key_list(&plan, &bench), run_key_list(&plan));
	assert_ne!(run_key_list(&bench.plan()), run_key_list(&plan));
}

#[test]
fn file_that_is_gone_has_no_key() {
	let bench = bench_of(FILE);
	let plan = bench.plan();
	bench.disk.write("b/b.txt", "2");
	bench.disk.remove("a.txt");
	let key_list = view_key_list(&plan, &bench);
	assert_eq!(key_list[0], None);
	assert_ne!(key_list[1], run_key_list(&plan)[1]);
	assert!(key_list[1].is_some());

	let folder = Bench::new(
		"[check.a]\ncommand = [\"x\"]\nmarker = \"p.json\"\ninput = [\"*.js\"]\n",
		&[("b/p.json", ""), ("b/a.js", "")],
	);
	let folder_plan = folder.plan();
	assert_eq!(
		view_key_list(&folder_plan, &folder),
		run_key_list(&folder_plan)
	);
	folder.disk.remove("b/p.json");
	assert_eq!(view_key_list(&folder_plan, &folder), [None]);
}

#[test]
fn nothing_to_run_has_no_key() {
	let bench = bench_of(FILE);
	bench.pass();
	assert_eq!(view_key_list(&bench.plan(), &bench), []);
	let mut skipped = bench_of(FILE);
	skipped.option.skip_list = vec!["a".to_owned()];
	assert_eq!(view_key_list(&skipped.plan(), &skipped), []);
}

#[test]
fn input_set_holds_every_file_of_the_keys() {
	let bench = bench_of(FILE);
	assert_eq!(path_list(&bench), ["a.txt", "b/b.txt", "dx/a.toml"]);
	assert_eq!(
		ready(&bench.plan(), "a").ignored_list,
		[PathBuf::from("note")]
	);
	bench.pass();
	assert_eq!(path_list(&bench), [""; 0]);
	bench.disk.write("a.txt", "2");
	assert_eq!(path_list(&bench), ["a.txt", "dx/a.toml"]);
}
