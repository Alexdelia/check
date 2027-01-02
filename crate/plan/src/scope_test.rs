use std::path::PathBuf;

use workspace::BaseDefinition;

use crate::Whole;
use crate::test_support::bench::Bench;

const FILE: &str =
	"[check.a]\ncommand = [\"x\", \"dx/a.toml\"]\nfile = [\"*.txt\"]\ninput = [\"*.dic\"]\n";
const FILE_LIST: [(&str, &str); 4] = [
	("a.txt", "a"),
	("b/b.txt", "b"),
	("dx/a.toml", "a"),
	("w.dic", "w"),
];

fn based(setting: &str, file_list: &[(&str, &str)]) -> Bench {
	let mut bench = Bench::new(setting, file_list);
	bench.as_base();
	bench
}

#[test]
fn touched_file_is_judged_alone() {
	let bench = based(FILE, &FILE_LIST);
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);
	bench.disk.write("b/b.txt", "2");
	assert_eq!(bench.outcome(), ["a run b/b.txt: new"]);
	bench.disk.rename("a.txt", "c.txt");
	assert_eq!(bench.outcome(), ["a run b/b.txt run c.txt: new"]);
	bench.disk.remove("b/b.txt");
	bench.disk.rename("c.txt", "a.txt");
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);
}

#[test]
fn what_enters_the_identity_puts_every_file_in_scope() {
	let change_list: [fn(&Bench); 5] = [
		|bench| bench.disk.write("dx/a.toml", "2"),
		|bench| bench.disk.remove("dx/a.toml"),
		|bench| bench.disk.write("w.dic", "2"),
		|bench| bench.disk.remove("w.dic"),
		|bench| bench.setting(&FILE.replace("\"x\"", "\"y\"")),
	];
	for change in change_list {
		let bench = based(FILE, &FILE_LIST);
		change(&bench);
		assert_eq!(bench.outcome(), ["a run a.txt run b/b.txt: new"]);
	}
	let mut unknown = based(FILE, &FILE_LIST);
	unknown.base.as_mut().unwrap().definition = BaseDefinition::Unknown;
	assert_eq!(unknown.outcome(), ["a run a.txt run b/b.txt: new"]);
	unknown.base.as_mut().unwrap().definition = BaseDefinition::Same;
	assert_eq!(unknown.outcome(), ["a skipped Untouched"]);
}

#[test]
fn configuration_that_was_deleted_puts_every_file_in_scope() {
	let bench = based(
		"preset = [\"typos\"]\n",
		&[("a/b.txt", "b"), ("a/typos.toml", "")],
	);
	bench.disk.remove("a/typos.toml");
	assert_eq!(bench.outcome(), ["typos run a/b.txt run check.toml: new"]);
}

#[test]
fn changed_shell_concerns_programs_and_its_lock_the_policies() {
	let setting = "preset = [\"no-node\"]\n[shell]\nnix = true\n[check.a]\ncommand = [\"x\"]\n";
	let mut bench = based(setting, &[("flake.lock", "1"), ("package.json", "")]);
	assert_eq!(
		bench.outcome(),
		["no-node skipped Untouched", "a skipped Untouched"]
	);
	bench.shell_changed = true;
	assert_eq!(
		bench.outcome(),
		["no-node skipped Untouched", "a run project: new"]
	);
	bench.disk.write("flake.lock", "2");
	assert!(bench.outcome()[0].starts_with("no-node run "));
}

#[test]
fn folder_is_judged_when_an_input_is_touched_even_a_deleted_one() {
	let setting = "[check.a]\ncommand = [\"x\"]\nmarker = \"w.dic\"\ninput = [\"*.txt\"]\n";
	let change_list: [fn(&Bench); 3] = [
		|bench| bench.disk.write("a.txt", "2"),
		|bench| bench.disk.remove("a.txt"),
		|bench| bench.disk.write("new.txt", ""),
	];
	for change in change_list {
		let bench = based(setting, &FILE_LIST);
		bench.disk.write("dx/a.toml", "2");
		assert_eq!(bench.outcome(), ["a skipped Untouched"]);
		change(&bench);
		assert_eq!(bench.outcome(), ["a run /: new"]);
	}
}

#[test]
fn folder_that_exclude_gives_back_is_in_scope() {
	let setting = "[check.a]\ncommand = [\"x\"]\nmarker = \"m\"\ninput = [\"*/a.txt\"]\n";
	let file_list = [("one/m", ""), ("one/a.txt", ""), ("two/m", "")];
	for excluding in [
		format!("{setting}exclude = [\"one/\"]\n"),
		format!("exclude = [\"one/\"]\n{setting}"),
	] {
		let bench = based(&excluding, &file_list);
		assert_eq!(bench.outcome(), ["a skipped Untouched"]);
		bench.setting(setting);
		assert_eq!(bench.outcome(), ["a run one/ run two/: new"]);
	}
}

#[test]
fn input_of_a_project_is_no_limit() {
	let setting = "[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\"]\n";
	let bench = based(setting, &FILE_LIST);
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);
	bench.disk.write("dx/a.toml", "2");
	assert_eq!(bench.outcome(), ["a run project: new"]);
}

#[test]
fn target_of_a_linked_input_is_an_input() {
	let bench = Bench::new(
		"[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\"]\n",
		&[("real.md", "1")],
	);
	bench.disk.link("a.txt", "real.md");
	bench.pass();
	let mut based = bench;
	based.as_base();
	based.disk.write("real.md", "2");
	assert_eq!(based.outcome(), ["a run project: input a.txt changed"]);
}

#[test]
fn folder_reads_what_is_below_it_and_what_no_folder_owns() {
	let setting = "[check.a]\ncommand = [\"x\"]\nmarker = \"package.json\"\ninput = [\"*.js\", \"package.json\"]\n";
	let file_list = [
		("a/package.json", ""),
		("a/x.js", "a"),
		("b/package.json", ""),
		("b/x.js", "b"),
		("top.js", "t"),
	];
	let bench = based(setting, &file_list);
	bench.disk.write("a/x.js", "2");
	assert_eq!(bench.outcome(), ["a run a/: new"]);
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.disk.remove("b/x.js");
	assert_eq!(bench.outcome(), ["a passed 1 run b/: changed b/x.js"]);
	bench.pass();
	bench.disk.write("top.js", "2");
	assert_eq!(bench.outcome(), ["a run a/ run b/: changed top.js"]);
	bench.pass();
	bench.disk.write("a/new.js", "");
	assert_eq!(bench.outcome(), ["a passed 1 run a/: changed a/new.js"]);
}

#[test]
fn folder_inside_another_reads_what_the_outer_one_owns() {
	let setting =
		"[check.a]\ncommand = [\"x\"]\nmarker = \"p.json\"\ninput = [\"*.js\", \"p.json\"]\n";
	let file_list = [
		("a/p.json", ""),
		("a/x.js", ""),
		("a/b/p.json", ""),
		("a/b/x.js", ""),
		("c/p.json", ""),
	];
	let bench = based(setting, &file_list);
	bench.disk.write("a/x.js", "2");
	assert_eq!(bench.outcome(), ["a run a/ run a/b/: new"]);
	bench.disk.write("a/x.js", "");
	bench.disk.write("a/b/x.js", "2");
	assert_eq!(bench.outcome(), ["a run a/ run a/b/: new"]);
}

#[test]
fn script_without_an_extension_is_judged_by_its_first_line() {
	let bench = Bench::new("preset = [\"shellcheck\"]\n", &[("one", ""), ("two", "")]);
	bench.disk.write("one", "#!/usr/bin/env bash\n");
	bench.disk.write("two", "#!/usr/bin/env python3\n");
	bench.disk.mode("one", 0o755);
	bench.disk.mode("two", 0o755);
	assert_eq!(bench.outcome(), ["shellcheck run one: new"]);
	bench.disk.write("two", "#!/bin/sh\n");
	assert_eq!(bench.outcome(), ["shellcheck run one run two: new"]);
}

#[test]
fn asked_paths_are_the_scope_and_nothing_else_widens_it() {
	let mut bench = based(FILE, &FILE_LIST);
	bench.setting(&FILE.replace("\"x\"", "\"y\""));
	bench.shell_changed = true;
	bench.option.full = true;
	bench.option.path_list = vec![PathBuf::from("./b/")];
	let plan = bench.plan();
	assert_eq!(plan.scope.whole, None);
	assert_eq!(plan.scope.touched_set, [PathBuf::from("b/b.txt")].into());
	assert_eq!(bench.outcome(), ["a run b/b.txt: new"]);

	for wrong in ["none.txt", "../a.txt", "/a.txt", "b/b.tx"] {
		bench.option.path_list = vec![PathBuf::from("a.txt"), PathBuf::from(wrong)];
		assert_eq!(
			bench.try_plan().unwrap_err().to_string(),
			format!("no file of the project is at '{wrong}'")
		);
	}
	bench.disk.remove("a.txt");
	bench.option.path_list = vec![PathBuf::from("a.txt")];
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);
}

#[test]
fn empty_scope_is_told_with_its_base() {
	let mut bench = based(FILE, &FILE_LIST);
	let scope = bench.plan().scope;
	assert!(scope.is_empty());
	assert_eq!(scope.base.as_deref(), Some("main"));

	bench.option.full = true;
	let full = bench.plan().scope;
	assert!(!full.is_empty());
	assert_eq!(full.whole, Some(Whole::Full));

	bench.option.full = false;
	bench.base = None;
	assert_eq!(bench.plan().scope.whole, Some(Whole::NoGit));
	let mut workspace = bench.workspace();
	workspace.is_default_branch = true;
	let default = bench.plan_of(&workspace).unwrap();
	assert_eq!(default.scope.whole, Some(Whole::DefaultBranch));
}

#[test]
fn file_that_enters_a_check_by_its_setting_is_judged() {
	for (before, after) in [
		("exclude = [\"b\"]\n", ""),
		("", "[check.a]\nfile = [\"*.txt\", \"*.md\"]\n"),
	] {
		let check = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.txt\"]\ninput = []\n";
		let file_list = [("a.txt", ""), ("b/b.txt", ""), ("c.md", "")];
		let bench = based(&format!("{before}{check}"), &file_list);
		bench.pass();
		assert_eq!(bench.outcome(), ["a skipped Untouched"]);
		let changed = if after.is_empty() {
			check.to_owned()
		} else {
			check.replace("[\"*.txt\"]", "[\"*.txt\", \"*.md\"]")
		};
		bench.setting(&changed);
		assert!(bench.outcome()[0].contains(" run "), "{before}{after}");
	}
}

#[test]
fn listing_counts_paths_and_not_contents() {
	let bench = based("preset = [\"ruff\"]\n", &[("a.py", "a"), ("b.py", "b")]);
	bench.disk.write("a.py", "2");
	assert_eq!(bench.outcome(), ["ruff run a.py: new"]);
	bench.pass();
	bench.disk.write("c.py", "");
	assert_eq!(
		bench.outcome(),
		["ruff run a.py run b.py run c.py: listing changed"]
	);
}

#[test]
fn asked_file_that_enters_a_check_widens_it() {
	let mut bench = based(FILE, &FILE_LIST);
	for name in ["dx/a.toml", "w.dic"] {
		bench.disk.write(name, "2");
		bench.option.path_list = vec![PathBuf::from(name)];
		assert_eq!(bench.outcome(), ["a run a.txt run b/b.txt: new"], "{name}");
	}
}

#[test]
fn asked_file_widens_by_the_listing_only_when_it_is_known_to_be_new() {
	let mut bench = based("preset = [\"ruff\"]\n", &[("a.py", "a"), ("b.py", "b")]);
	bench.option.path_list = vec![PathBuf::from("a.py")];
	assert_eq!(bench.outcome(), ["ruff run a.py: new"]);
	bench.disk.write("c.py", "");
	bench.option.path_list = vec![PathBuf::from("c.py")];
	assert_eq!(bench.outcome(), ["ruff run a.py run b.py run c.py: new"]);
	bench.base = None;
	assert_eq!(bench.outcome(), ["ruff run c.py: new"]);
}
