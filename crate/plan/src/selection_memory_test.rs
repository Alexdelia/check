use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use setting::{FileRule, PatternSet};
use tempfile::TempDir;
use workspace::Workspace;

use crate::survey::Survey;
use crate::test_support::bench::Bench;

const FILE_LIST: [(&str, &str); 8] = [
	("a.py", ""),
	("build.sh", "#!/bin/sh\n"),
	("run", "#!/usr/bin/env bash\n"),
	("tool/serve", "#!/usr/bin/env python3\n"),
	("vendor/own/x.py", ""),
	("vendor/y.py", ""),
	("web/a.ts", ""),
	("web/b.py", ""),
];
const SETTING: &str = r#"
exclude = ["vendor/**", "!vendor/own/**"]

[check.all]
command = ["x"]

[check.bash]
preset = "shellcheck"

[check.less]
command = ["x", "{file}"]
file = ["*.py"]
input = []
exclude = ["web/**"]

[check.python]
command = ["x", "{file}"]
file = ["*.py"]
input = []

[check.regex_exclude]
command = ["x", "{file}"]
file = ["*.py"]
input = []
exclude = [{ regex = "^web/" }]

[check.regex_exclude_other]
command = ["x", "{file}"]
file = ["*.py"]
input = []
exclude = [{ regex = "^a" }]

[check.regex_file]
command = ["x", "{file}"]
file = ["*.py", { regex = "^web/" }]
input = []

[check.web]
command = ["x"]
input = ["/web/**", "!*.py"]
"#;

type Selection = Vec<(Vec<Vec<usize>>, bool)>;

fn bench() -> Bench {
	let bench = Bench::new(SETTING, &FILE_LIST);
	for name in ["build.sh", "run", "tool/serve"] {
		bench.disk.mode(name, 0o755);
	}
	bench
}

fn rule_list(workspace: &Workspace) -> Vec<FileRule> {
	let mut rule_list = Vec::new();
	for check in &workspace.project.check_list {
		rule_list.push(check.file.clone());
		rule_list.extend(check.input.clone());
		rule_list.extend(check.glob_list.iter().map(|glob| glob.rule.clone()));
	}
	let python = FileRule::new(&["*.py".to_owned()], &[]).unwrap();
	rule_list.push(FileRule {
		setting_file_set: Arc::new(BTreeSet::from([PathBuf::from("a.py")])),
		..python.clone()
	});
	for name in ["a.py", "web/b.py"] {
		rule_list.push(FileRule {
			path_set: Some(Arc::new(BTreeSet::from([PathBuf::from(name)]))),
			..python.clone()
		});
	}
	rule_list.push(FileRule {
		addition: Some(Box::new(rule_list.first().unwrap().clone())),
		..python.clone()
	});
	rule_list.push(python);
	let script_list: Vec<FileRule> = rule_list
		.iter()
		.filter(|rule| !rule.shebang_list.is_empty())
		.map(|rule| FileRule {
			script_folder: Some(PatternSet::default()),
			..rule.clone()
		})
		.collect();
	assert!(!script_list.is_empty());
	rule_list.extend(script_list.iter().cloned().map(|rule| FileRule {
		rewrites: true,
		script_folder: None,
		..rule
	}));
	rule_list.extend(script_list);
	rule_list
}

fn selection(survey: &Survey<'_>, rule_list: &[FileRule]) -> Selection {
	rule_list
		.iter()
		.map(|rule| {
			(
				vec![
					survey.unit_file_list(rule),
					survey.input_list(rule),
					survey.outside_script_list(rule),
					survey.unknown_script_list(rule),
				],
				survey.is_any_kept(rule),
			)
		})
		.collect()
}

fn agree(bench: &Bench, folder: &TempDir) {
	let workspace = bench.workspace();
	let survey = || Survey::new(workspace.view(), &workspace.project.exclude);
	let rule_list = rule_list(&workspace);
	let computed = selection(&survey(), &rule_list);
	for round in ["written", "read"] {
		let remembering = survey().with_memory(folder.path());
		assert_eq!(selection(&remembering, &rule_list), computed, "{round}");
		remembering.keep_selection();
	}
	let read_only = survey().with_memory(folder.path());
	assert_eq!(selection(&read_only, &rule_list), computed);
	assert!(!read_only.script.is_read());
}

#[test]
fn selection_from_memory_is_the_one_computed() {
	let folder = tempfile::tempdir().unwrap();
	let bench = bench();
	agree(&bench, &folder);
	bench.disk.write("web/c.py", "");
	agree(&bench, &folder);
	bench.disk.write("tool/serve", "#!/bin/bash\n");
	agree(&bench, &folder);
	bench.disk.mode("run", 0o644);
	agree(&bench, &folder);
	bench.disk.write("run", "#!/usr/bin/with-contenv bash\n");
	agree(&bench, &folder);
	bench.disk.rename("a.py", "b.py");
	agree(&bench, &folder);
	bench.disk.remove("vendor/y.py");
	bench.disk.link("vendor/y.py", "../b.py");
	agree(&bench, &folder);
}

#[test]
fn content_of_a_file_with_an_extension_leaves_the_selection_known() {
	let folder = tempfile::tempdir().unwrap();
	let bench = bench();
	agree(&bench, &folder);
	bench.disk.write("a.py", "print()\n");
	bench.disk.write("web/a.ts", "#!/bin/bash\n");
	agree(&bench, &folder);
	assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn broken_memory_is_computed_again() {
	let folder = tempfile::tempdir().unwrap();
	let bench = bench();
	agree(&bench, &folder);
	for entry in fs::read_dir(folder.path()).unwrap() {
		let path = entry.unwrap().path();
		let mut byte_list = fs::read(&path).unwrap();
		byte_list.truncate(byte_list.len().div_euclid(2));
		fs::write(path, byte_list).unwrap();
	}
	agree(&bench, &folder);
}

#[test]
fn regex_of_the_whole_project_is_asked_again_when_it_changed() {
	let folder = tempfile::tempdir().unwrap();
	for (regex, count) in [("^web/", 1), ("^a", 1), ("^none", 2)] {
		let setting = format!(
			"exclude = [{{ regex = \"{regex}\" }}]\n[check.a]\ncommand = [\"x\", \"{{file}}\"]\nfile = [\"*.py\"]\ninput = []\n"
		);
		let bench = Bench::new(&setting, &[("a.py", ""), ("web/b.py", "")]);
		let workspace = bench.workspace();
		let survey =
			Survey::new(workspace.view(), &workspace.project.exclude).with_memory(folder.path());
		let python = FileRule::new(&["*.py".to_owned()], &[]).unwrap();
		assert_eq!(survey.unit_file_list(&python).len(), count, "{regex}");
		survey.keep_selection();
	}
}

#[test]
fn file_a_regex_gives_up_on_stays_unsure_in_the_next_run() {
	const HARD: &str = "{ regex = '^(?!b)(a|aa|a.)+$(?<!a)' }";
	let long = format!("{letter}!!", letter = "a".repeat(80));
	for (top, line) in [
		(String::new(), format!("file = [{HARD}]")),
		(
			String::new(),
			format!("file = [\"**\"]\nexclude = [{HARD}]"),
		),
		(
			format!("exclude = [{HARD}]\n"),
			"file = [\"**\"]".to_owned(),
		),
	] {
		let folder = tempfile::tempdir().unwrap();
		let setting = format!("{top}[check.a]\nformat = [\"a\"]\ninput = []\n{line}\n");
		let bench = Bench::new(&setting, &[(&long, "")]);
		for round in ["first", "second"] {
			let workspace = bench.workspace();
			let survey = Survey::new(workspace.view(), &workspace.project.exclude)
				.with_memory(folder.path());
			let rule = &workspace.project.check_list.first().unwrap().file;
			assert!(!survey.unit_file_list(rule).is_empty(), "{round} {setting}");
			assert!(rule.is_unsure(long.as_ref()), "{round} {setting}");
			survey.keep_selection();
		}
	}
}

#[test]
fn selection_of_a_linter_is_not_the_one_of_a_formatter() {
	let folder = tempfile::tempdir().unwrap();
	let bench = Bench::new(
		"preset = [\"shellcheck\"]\n",
		&[(".zshrc", "# shellcheck shell=bash\n")],
	);
	let workspace = bench.workspace();
	let linter = FileRule {
		shebang_list: vec!["bash".to_owned(), "sh".to_owned()],
		..FileRule::new(&["*.sh".to_owned()], &[]).unwrap()
	};
	let formatter = FileRule {
		rewrites: true,
		..linter.clone()
	};
	for (rule, count) in [(linter, 1), (formatter, 0)] {
		let survey =
			Survey::new(workspace.view(), &workspace.project.exclude).with_memory(folder.path());
		assert_eq!(survey.unit_file_list(&rule).len(), count);
		survey.keep_selection();
	}
}
