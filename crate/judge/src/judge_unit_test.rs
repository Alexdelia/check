use std::path::{Path, PathBuf};

use capture::{Call, StepEnd};
use setting::CommandGroup;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::test_support::{
	Bench, FakeTool, check_of, failed_name_list, file_list_of, passed_name_list, ran,
};

const EXCLUDED: &str =
	"[check.tool]\ncommand = [\"tool\"]\nmarker = \"p\"\ninput = [\"**\"]\nexclude = [\"gen/\"]\n";

fn folder_set(mut bench: Bench, folder_list: &[&str]) -> Bench {
	bench.check.folder_set = folder_list.iter().map(PathBuf::from).collect();
	bench
}

fn place_list(bench: &Bench, tool: &FakeTool<'_>) -> Vec<String> {
	tool.call_list
		.borrow()
		.iter()
		.map(Call::directory)
		.zip(tool.argv_list())
		.map(|(folder, argv)| {
			let inside = folder.strip_prefix(bench.root()).unwrap();
			format!("{inside}: {argv}", inside = inside.display())
		})
		.collect()
}

fn unit(argv: &[&str], folder_list: &[&str]) -> Bench {
	let subject_list = folder_list
		.iter()
		.map(|folder| Subject::Directory(PathBuf::from(folder)))
		.collect();
	let mut bench = Bench::new(argv, subject_list);
	bench.check = check_of(EXCLUDED);
	bench.command.finding_exit_list = vec![1_i32];
	folder_set(bench, folder_list)
}

fn judged(answer: fn() -> StepEnd) -> Judgment {
	unit(&["tool"], &["one"]).judge(&FakeTool::new(|_| answer()))
}

#[test]
fn file_is_judged_in_the_folder_of_its_configuration() {
	let mut bench = folder_set(
		Bench::of_file(
			&["tool", "--"],
			&["one/b.py", "one/a.py", "two/a.py", "a.py", "one/deep/c.py"],
		),
		&["one", "two"],
	);
	bench.command.argv_group_list = vec![CommandGroup {
		argv: vec!["tool".to_owned(), "--two".to_owned(), "--".to_owned()],
		directory: PathBuf::from("two"),
		fix: Some(vec!["repair".to_owned(), "--two".to_owned()]),
	}];
	bench.command.fix = Some(vec!["repair".to_owned()]);
	let tool = FakeTool::new(|call| {
		if file_list_of(call).contains(&"b.py".to_owned()) {
			ran(1, "b.py:1: error: bad\n")
		} else {
			ran(0, "")
		}
	});
	let judgment = bench.judge(&tool);
	assert_eq!(
		place_list(&bench, &tool),
		[
			": tool -- a.py",
			"one: tool -- a.py b.py deep/c.py",
			"two: tool --two -- a.py",
			"one: tool -- a.py deep/c.py"
		]
	);
	assert_eq!(failed_name_list(&judgment), ["one/b.py"]);
	assert_eq!(passed_name_list(&judgment).len(), 4);
	assert!(
		judgment
			.text
			.starts_with("$ tool -- a.py\n$ tool -- a.py b.py deep/c.py\nin one\n"),
		"{text}",
		text = judgment.text
	);
	let repair = FakeTool::new(|_| ran(0, ""));
	assert_eq!(bench.repair(&repair).failed_list, []);
	assert_eq!(
		place_list(&bench, &repair),
		[
			": repair a.py",
			"one: repair a.py b.py deep/c.py",
			"two: repair --two a.py"
		]
	);
}

#[test]
fn unit_is_given_every_file_it_owns() {
	let mut bench = unit(&["tool", "{file}"], &["one", "one/deep", "two"]);
	bench.project_list = ["one/b", "one/a", "one/deep/c", "gen/d", "e"]
		.map(PathBuf::from)
		.to_vec();
	let tool = FakeTool::new(|_| ran(0, ""));
	let judgment = bench.judge(&tool);
	assert_eq!(
		place_list(&bench, &tool),
		["one: tool a b", "one/deep: tool c"]
	);
	assert_eq!(passed_name_list(&judgment), ["one", "one/deep", "two"]);
}

#[test]
fn names_that_fit_no_command_line_are_never_split() {
	let mut bench = unit(&["tool", "{file}"], &["one"]);
	let long = "x".repeat(250);
	bench.project_list = (0_i32..5_000_i32)
		.map(|number| Path::new("one").join(format!("{long}{number}")))
		.collect();
	let tool = FakeTool::new(|_| ran(0, ""));
	let judgment = bench.judge(&tool);
	let JudgeEnd::Broken(breakage) = &judgment.end else {
		panic!("{end:?}", end = judgment.end);
	};
	assert_eq!(
		breakage.message,
		"one: the names of 5000 files are too long for 1 command, 'exclude' takes files away"
	);
	assert_eq!(place_list(&bench, &tool), [""; 0]);
}

#[test]
fn finding_in_an_excluded_file_is_a_number() {
	let mut bench = unit(&["tool"], &[""]);
	for name in ["gen/a", "gen/b"] {
		bench.write(name, "");
	}
	bench.project_list = ["gen/a", "gen/b"].map(PathBuf::from).to_vec();
	let tool = FakeTool::new(|_| ran(1, "gen/a:1: error: bad\ngen/b:2: error: bad\n"));
	let judgment = bench.judge(&tool);
	assert_eq!(failed_name_list(&judgment), [""; 0]);
	assert_eq!(judgment.end, JudgeEnd::Judged);
	assert_eq!(
		judgment.remark_list[0].message,
		"tool: 2 findings in files that 'exclude' takes away"
	);
	bench.check = check_of(&EXCLUDED.replace("gen/", "other/"));
	bench.check.folder_set = [PathBuf::new()].into();
	assert_ne!(bench.judge(&tool).failed_list, []);
}

#[test]
fn finding_beside_excluded_ones_fails() {
	let bench = unit(&["tool"], &[""]);
	bench.write("gen/a", "");
	for output in [
		"gen/a:1: error: bad\nsrc/b:2: error: bad\n",
		"src/b:2: error: bad\n",
	] {
		let judgment = bench.judge(&FakeTool::new(|_| ran(1, output)));
		assert_eq!(judgment.failed_list.len(), 1, "{output}");
		assert_eq!(judgment.failed_list[0].failure.finding_list.len(), 1);
	}
}

#[test]
fn failure_without_a_finding_stays_a_failure() {
	assert_eq!(judged(|| ran(1, "")).failed_list.len(), 1);
	assert_eq!(
		judged(|| ran(1, "cannot read the plugin\n"))
			.failed_list
			.len(),
		1
	);
	assert_eq!(judged(|| ran(0, "")).failed_list.len(), 0);
}

#[test]
fn excluded_finding_that_2_units_tell_counts_once() {
	let bench = unit(&["tool"], &["one", "one/deep"]);
	for name in ["one/gen/a", "one/deep/gen/b"] {
		bench.write(name, "");
	}
	let judgment = bench.judge(&FakeTool::new(|call| {
		if call.directory().ends_with("deep") {
			ran(1, "gen/b:2: error: bad\n")
		} else {
			ran(
				1,
				"gen/a:1: error: bad\ndeep/gen/b:2: error: bad\ndeep/gen/b:2: error: worse\n",
			)
		}
	}));
	assert_eq!(passed_name_list(&judgment), ["one", "one/deep"]);
	assert_eq!(
		judgment.remark_list[0].message,
		"tool: 3 findings in files that 'exclude' takes away"
	);
}
