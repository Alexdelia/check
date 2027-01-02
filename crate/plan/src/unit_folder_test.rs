use std::collections::BTreeSet;
use std::path::PathBuf;

use setting::{ConfigName, DirectoryRule, UnitFolder, UnitRule};

use crate::test_support::bench::Bench;
use crate::test_support::outcome::outcome_list;

const MARKED: &str =
	"[check.a]\ncommand = [\"x\"]\nmarker = \"p.json\"\ninput = [\"p.json\", \"check.toml\"]\n";

fn outermost_plan(
	bench: &Bench,
	folder_list: &[&str],
	rule: DirectoryRule,
) -> (Vec<String>, Vec<String>) {
	let mut workspace = bench.workspace();
	let check = &mut workspace.project.check_list[0];
	check.folder_set = folder_list
		.iter()
		.map(PathBuf::from)
		.collect::<BTreeSet<_>>();
	check.unit = UnitRule::Directory(UnitFolder {
		marker_list: vec![ConfigName {
			path: PathBuf::from("p.json"),
			table: None,
		}],
		rule,
	});
	let plan = bench.plan_of(&workspace).unwrap();
	(outcome_list(&plan), plan.warning_list)
}

#[test]
fn excluded_folder_is_no_unit_and_an_idle_exclude_is_told() {
	let bench = Bench::new(
		&format!("{MARKED}exclude = [\"old\", \"never/\"]\n"),
		&[("old/p.json", ""), ("new/p.json", "")],
	);
	assert_eq!(bench.outcome(), ["a run new/: new"]);
	assert_eq!(
		bench.plan().warning_list,
		["check.toml:5: check.a: 'never/' matches no file"]
	);
}

#[test]
fn file_in_no_folder_is_told() {
	let bench = Bench::new(
		MARKED,
		&[
			("one/p.json", ""),
			("one/a.py", ""),
			("two/p.json", ""),
			("script/b.py", ""),
			("script/c.py", ""),
		],
	);
	let (outcome, warning_list) = outermost_plan(&bench, &["one", "two"], DirectoryRule::Outermost);
	assert_eq!(outcome, ["a run one/ run two/: new"]);
	assert_eq!(
		warning_list,
		[
			"check.a: judges one/, two/, 3 files are in none of them: check.toml +2; [check.a] directory = \".\" judges all"
		]
	);
	for (folder_list, rule) in [
		(&["one", "two"][..], DirectoryRule::Nearest),
		(&[], DirectoryRule::Outermost),
	] {
		assert_eq!(outermost_plan(&bench, folder_list, rule).1, [""; 0]);
	}
}

#[test]
fn root_is_a_unit_without_a_marker() {
	let bench = Bench::new(&MARKED.replace("\"p.json\", ", ""), &[]);
	for rule in [DirectoryRule::Outermost, DirectoryRule::Root] {
		let (outcome, warning_list) = outermost_plan(&bench, &[""], rule);
		assert_eq!(outcome, ["a run /: new"]);
		assert_eq!(warning_list, [""; 0]);
	}
	assert_eq!(
		outermost_plan(&bench, &[""], DirectoryRule::Nearest).0,
		["a skipped NoFile"]
	);
}

#[test]
fn work_folder_of_a_file_is_read_by_what_runs_in_it() {
	let bench = Bench::new(MARKED, &[("one/p.json", ""), ("one/x/p.json", "")]);
	let check = bench.workspace().project.check_list.remove(0);
	let found: Vec<&str> = ["one/a", "one/x/a", "b"]
		.map(|path| check.folder_of(path.as_ref()).to_str().unwrap())
		.to_vec();
	assert_eq!(found, ["one", "one/x", ""]);
}

#[test]
fn exclude_that_takes_no_folder_away_is_told_once() {
	let bench = Bench::new(
		&format!("{MARKED}exclude = [\"old/\",\n\"new/gen.json\", \"never/\", \"!keep\"]\n"),
		&[
			("keep", ""),
			("new/gen.json", ""),
			("new/p.json", ""),
			("old/p.json", ""),
		],
	);
	assert_eq!(
		bench.plan().warning_list,
		[
			"check.toml:6: check.a: 'new/gen.json' in 'exclude' takes no judged folder away: take it out, leave the files out or allow their findings in the configuration of the tool or in the file itself",
			"check.toml:6: check.a: 'never/' matches no file"
		]
	);
}
