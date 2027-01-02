use std::path::{Path, PathBuf};

use crate::test_support::folder_preset::folder_check;
use crate::test_support::sample_load::{command_of, shown};
use crate::{ArgvGroup, Check, CommandGroup, DirectoryRule, Kind, ToolFormat, UnitRule};

fn check(setting: &str, file_list: &[(&str, &str)]) -> Check {
	folder_check(setting, file_list).unwrap()
}

fn folder_list(setting: &str, file_list: &[(&str, &str)]) -> Vec<String> {
	check(setting, file_list)
		.folder_set
		.iter()
		.map(|folder| folder.display().to_string())
		.collect()
}

fn format_of(check: Check) -> ToolFormat {
	let Kind::Format(format) = check.kind else {
		panic!("check '{name}' is no format", name = check.name);
	};
	format
}

fn group(argv: &[&str], directory: &str, fix: Option<&[&str]>) -> CommandGroup {
	let owned = |word_list: &[&str]| -> Vec<String> {
		word_list.iter().map(|&word| word.to_owned()).collect()
	};
	CommandGroup {
		argv: owned(argv),
		directory: PathBuf::from(directory),
		fix: fix.map(owned),
	}
}

#[test]
fn configuration_at_the_root_decides_over_one_below() {
	let file_list = [
		(".flake", ""),
		("a.py", ""),
		("vendor/x/a.py", ""),
		("vendor/x/tox.ini", "[flake]\nignore = E,W,F\n"),
	];
	assert_eq!(folder_list("preset = [\"flake\"]", &file_list), [""]);
	let below = check("preset = [\"flake\"]", &file_list[1..]);
	assert_eq!(
		below.folder_of(Path::new("vendor/x/a.py")),
		Path::new("vendor/x")
	);
	assert_eq!(below.folder_of(Path::new("vendor/a.py")), Path::new(""));
	assert_eq!(below.start, DirectoryRule::Outermost);
}

#[test]
fn shared_file_without_the_table_of_the_tool_chooses_no_folder() {
	let chosen = folder_list(
		"preset = [\"flake\"]",
		&[
			("one/setup.cfg", "[metadata]\n"),
			("two/deep/.flake", ""),
			("two/setup.cfg", "[flake]\n"),
		],
	);
	assert_eq!(chosen, ["two"]);
}

#[test]
fn explicit_directory_wins() {
	let found = check(
		"[check.flake]\ndirectory = \"one\"\n",
		&[("two/.flake", "")],
	);
	assert!(found.folder_set.is_empty());
	assert_eq!(found.folder_of(Path::new("two/a.py")), Path::new("one"));
	let unit = folder_list("[check.solve]\ndirectory = \"one\"\n", &[("solve.ini", "")]);
	assert_eq!(unit, ["one"]);
}

#[test]
fn given_configuration_is_asked_for_its_patterns() {
	let format = format_of(check(
		"[check.ink]\nconfig = \"dx/ink.toml\"\n",
		&[("dx/ink.toml", "exclude = 'gen'\n")],
	));
	assert_eq!(
		format.argv,
		[
			"ink",
			"--quiet",
			"--config",
			"{root}/dx/ink.toml",
			"--force-exclude",
			"(?-x:gen)",
			"-"
		]
	);
}

#[test]
fn unit_is_the_outermost_configured_folder_or_the_root() {
	let root = [("one/solve.ini", ""), ("pyproject.toml", "[tool.solve]\n")];
	assert_eq!(folder_list("preset = [\"solve\"]", &root), [""]);
	assert_eq!(folder_list("preset = [\"solve\"]", &[("a.py", "")]), [""]);
	let below = [
		("one/solve.ini", ""),
		("one/deep/solve.ini", ""),
		("two/setup.cfg", "[solve]\n"),
	];
	assert_eq!(folder_list("preset = [\"solve\"]", &below), ["one", "two"]);
	let UnitRule::Directory(folder) = check("preset = [\"solve\"]", &below).unit else {
		panic!("no folder");
	};
	assert_eq!(folder.rule, DirectoryRule::Outermost);
}

#[test]
fn root_stands_in_only_for_a_project_without_a_marked_folder() {
	let file_list = [("one/solve.ini", ""), ("two/solve.ini", ""), ("a.py", "")];
	for setting in [
		"[check.solve]\nexclude = [\"one/\", \"two/\"]\n",
		"exclude = [\"one/\", \"two/\"]\n[check.solve]\n",
		"exclude = [\"one/\"]\n[check.solve]\nexclude = [\"two/\"]\n",
	] {
		assert_eq!(folder_list(setting, &file_list), [""; 0], "{setting}");
	}
	let excluding = "[check.solve]\nexclude = [\"one/\"]\n";
	assert_eq!(folder_list(excluding, &file_list), ["two"]);
	assert_eq!(folder_list(excluding, &[("one/a.py", "")]), [""]);
	let of_preset = [("sample/solve.ini", ""), ("a.py", "")];
	assert_eq!(folder_list(excluding, &of_preset), [""]);
}

#[test]
fn target_is_left_to_a_configuration_that_names_it() {
	let file_list = [
		("one/solve.ini", "[solve]\nstrict = true\n"),
		("two/pyproject.toml", "[tool.solve]\nfiles = [\"src\"]\n"),
		(
			"three/pyproject.toml",
			"[tool.solve]\n[tool.setuptools]\npackages = [\"a\"]\n",
		),
	];
	let command = command_of(check("preset = [\"solve\"]", &file_list));
	assert_eq!(command.argv, ["solve", "--strict", ".", "--own"]);
	assert_eq!(
		command.argv_group_list,
		[group(&["solve", "--strict", "--own"], "two", None)]
	);
	let own = command_of(check(
		"[check.solve]\ntarget = [\"src\", \"test\"]\n",
		&file_list,
	));
	assert_eq!(own.argv, ["solve", "--strict", "src", "test", "--own"]);
	assert_eq!(own.argv_group_list, []);
}

#[test]
fn variant_is_given_in_every_folder() {
	let command = command_of(check(
		"[check.solve]\nvariant = [[], [\"--more\"]]\n",
		&[("two/solve.ini", "files = src\n")],
	));
	assert_eq!(
		command.argv_group_list,
		[group(
			&["solve", "--strict", "--own", "{variant}"],
			"two",
			None
		)]
	);
}

#[test]
fn exclude_takes_marked_folders_away() {
	let file_list = [
		("a/lock.toml", ""),
		("a/deep/lock.toml", ""),
		("b/lock.toml", ""),
		("vendor/c/lock.toml", ""),
	];
	let every = ["a", "a/deep", "b", "vendor/c"];
	assert_eq!(folder_list("preset = [\"lock\"]", &file_list), every);
	for setting in [
		"[check.lock]\nexclude = [\"b\", \"vendor/\"]\n",
		"exclude = [\"vendor/\"]\n[check.lock]\nexclude = [{ regex = '^b/' }]\n",
		"[check.own]\ncommand = [\"own\"]\nmarker = \"lock.toml\"\nexclude = [\"b/\", \"vendor/**\", \"!a\"]\n",
	] {
		assert_eq!(
			folder_list(setting, &file_list),
			["a", "a/deep"],
			"{setting}"
		);
	}
	let found = check("[check.lock]\nexclude = [\"b\"]\n", &file_list);
	assert!(found.file.leaves_out(Path::new("b/x.py")));
	assert!(!found.file.leaves_out(Path::new("a/x.py")));
	assert_eq!(found.glob_list.len(), 1);
}

#[test]
fn target_is_for_a_preset_that_judges_folders() {
	let error = folder_check("[check.flake]\ntarget = [\"a\"]\n", &[]).unwrap_err();
	assert!(
		shown(&error)
			.starts_with("check.toml:2:1: key 'target' has no meaning on the preset 'flake'")
	);
}

#[test]
fn every_folder_hands_over_its_own_configuration() {
	let format = format_of(check(
		"preset = [\"ink\"]",
		&[
			("one/a.py", ""),
			("one/pyproject.toml", "[tool.ink]\nexclude = 'gen|old'\n"),
			(
				"two/pyproject.toml",
				"[tool.ink]\nextend-exclude = '''\n/gen # note\n'''\nexclude = 'a'\n",
			),
			("two/three/pyproject.toml", "[project]\n"),
		],
	));
	assert_eq!(format.argv, ["ink", "--quiet", "-"]);
	assert!(format.stdin);
	let given = |folder: &str, exclude: &str| ArgvGroup {
		argv: [
			"ink",
			"--quiet",
			"--config",
			&format!("{{root}}/{folder}/pyproject.toml"),
			"--force-exclude",
			exclude,
			"-",
		]
		.map(str::to_owned)
		.to_vec(),
		ask_argv: None,
		directory: PathBuf::from(folder),
	};
	assert_eq!(
		format.argv_group_list,
		[
			given("one", "(?-x:gen|old)"),
			given("two", "(?-x:a)|(?x:/gen # note\n\n)"),
		]
	);
	assert_eq!(
		format.config_path_list,
		["one/pyproject.toml", "two/pyproject.toml"].map(PathBuf::from)
	);
}

#[test]
fn unit_with_a_given_configuration_is_the_root() {
	let file_list = [("one/solve.ini", ""), ("dx/solve.ini", "")];
	for line in [
		"argument = [\"--use=dx/solve.ini\"]",
		"env = { SOLVE = \"{root}/dx/solve.ini\" }",
	] {
		let setting = format!("[check.solve]\n{line}\n");
		assert_eq!(folder_list(&setting, &file_list), [""], "{line}");
	}
	assert_eq!(
		folder_list("[check.solve]\nargument = [\"--strict\"]\n", &file_list),
		["dx", "one"]
	);
	assert_eq!(
		folder_list(
			"[check.lock]\nargument = [\"one\"]\n",
			&[("one/lock.toml", ""), ("two/lock.toml", "")]
		),
		["one", "two"]
	);
}

#[test]
fn shared_file_without_the_table_is_handed_over_too() {
	let shared = "[project]\nrequires-python = '>=3.9'\n";
	let format = format_of(check(
		"preset = [\"ink\"]",
		&[("a.py", ""), ("pyproject.toml", shared)],
	));
	assert_eq!(
		format.argv,
		["ink", "--quiet", "--config", "{root}/pyproject.toml", "-"]
	);
	assert_eq!(format.config_path_list, [PathBuf::from("pyproject.toml")]);
	let command = command_of(check(
		"preset = [\"solve\"]",
		&[("pyproject.toml", "[tool.other]\nfiles = [\"a\"]\n")],
	));
	assert_eq!(command.argv, ["solve", "--strict", ".", "--own"]);
}
