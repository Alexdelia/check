use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::test_support::sample_load::{failure_of, load_list, project};
use crate::{
	Check, FILE_NAME, HookSetting, NixSource, Project, ShellSetting, ShellSource, UnitRule, load,
};

fn check_of<'project>(project: &'project Project, name: &str) -> &'project Check {
	project
		.check_list
		.iter()
		.find(|check| check.name == name)
		.unwrap()
}

fn name_list(project: &Project) -> Vec<&str> {
	project
		.check_list
		.iter()
		.map(|check| check.name.as_str())
		.collect()
}

#[test]
fn empty_file_is_valid_and_warns() {
	let project = project("");
	assert_eq!(project.check_list.len(), 0);
	assert_eq!(project.warning_list.len(), 1);
	assert!(project.warning_list[0].contains("no check to run"));
	assert_eq!(project.base, None);
	assert_eq!(project.hook, HookSetting::default());
	assert_eq!(project.shell, ShellSetting::default());
	assert_eq!(project.source_list, [Path::new(FILE_NAME)]);
}

#[test]
fn top_of_the_file() {
	let project = project(
		"base = \"trunk\"\nexclude = [\"vendor\"]\npreset = [\"newline\"]\ntimeout = \"3m\"\n\
		[shell]\nnix = true\nattribute = \"ci\"\ninput = [\"dx/**\"]\n[hook]\nfix = false\nprotect = [\"main\", \"release/1\"]\n",
	);
	assert_eq!(project.base.as_deref(), Some("trunk"));
	assert_eq!(
		project.hook,
		HookSetting {
			fix: false,
			protect_list: vec!["main".to_owned(), "release/1".to_owned()],
		}
	);
	assert_eq!(
		project.shell,
		ShellSetting {
			input_list: vec!["dx/**".to_owned()],
			source: Some(ShellSource::Nix(NixSource {
				attribute: Some("ci".to_owned()),
				file: None,
			})),
			..ShellSetting::default()
		}
	);
	assert_eq!(project.warning_list, [""; 0]);
	let check = check_of(&project, "newline");
	assert_eq!(check.timeout, Some(Duration::from_mins(3)));
	assert!(check.file.selects(Path::new("a")));
	assert!(!check.file.selects(Path::new("vendor/a")));
}

#[test]
fn list_and_table_of_1_name_are_1_check() {
	let project = project(
		"preset = [\"newline\", \"shell-lint\"]\n[check.zeta]\ncommand = [\"z\"]\n\
		[check.shell-lint]\nhint = \"own\"\n[check.alpha]\ncommand = [\"a\"]\n",
	);
	assert_eq!(
		name_list(&project),
		["newline", "shell-lint", "zeta", "alpha"]
	);
	assert_eq!(
		check_of(&project, "shell-lint").hint.as_deref(),
		Some("own")
	);
}

#[test]
fn extended_file_comes_first_and_the_later_key_wins() {
	let project = load_list(&[
		(
			FILE_NAME,
			"base = \"own\"\nextend = [\"./dx/a.toml\", \"/store/b.toml\"]\nexclude = [\"own\"]\n\
			preset = [\"newline\", \"tidy\"]\n[check.x]\nhint = \"own\"\nenv = { A = \"own\" }\n",
		),
		(
			"dx/a.toml",
			"base = \"a\"\ntimeout = \"1m\"\nexclude = [\"a\"]\npreset = [\"newline\"]\n\
			[check.x]\ncommand = [\"a\"]\nhint = \"a\"\nenv = { A = \"a\", B = \"a\" }\n",
		),
		(
			"/store/b.toml",
			"timeout = \"2m\"\n[check.x]\ncommand = [\"b\"]\n[check.y]\ncommand = [\"y\"]\n\
			[shell]\nnix = true\nattribute = \"b\"\n",
		),
	])
	.unwrap();
	assert_eq!(name_list(&project), ["newline", "x", "y", "tidy"]);
	assert_eq!(project.base.as_deref(), Some("own"));
	assert_eq!(
		project.source_list,
		["dx/a.toml", "/store/b.toml", FILE_NAME].map(PathBuf::from)
	);
	assert!(project.shell.uses_nix());
	let merged = check_of(&project, "x");
	assert_eq!(merged.hint.as_deref(), Some("own"));
	assert_eq!(merged.timeout, Some(Duration::from_mins(2)));
	assert_eq!(merged.env_map["A"], "own");
	assert_eq!(merged.env_map["B"], "a");
	assert!(merged.definition().contains("\"b\""));
	let input = merged.input.as_ref().unwrap();
	let given = &check_of(&project, "newline").file;
	assert!(!given.selects(Path::new("a/1")));
	assert!(!given.selects(Path::new("own/1")));
	assert!(given.selects(Path::new("other/1")));
	assert!(input.selects(Path::new("other/1")));
}

#[test]
fn own_file_gives_back_what_the_shared_one_excludes() {
	let project = load_list(&[
		(
			FILE_NAME,
			"extend = [\"a.toml\"]\nexclude = [\"!vendor/own\"]\npreset = [\"newline\"]\n",
		),
		("a.toml", "exclude = [\"vendor\"]\n"),
	])
	.unwrap();
	let file = &check_of(&project, "newline").file;
	assert!(file.selects(Path::new("vendor/own/a")));
	assert!(!file.selects(Path::new("vendor/a")));
}

#[test]
fn check_of_an_extended_file_can_be_dropped() {
	let shared = "preset = [\"pattern\"]\n[check.x]\ncommand = [\"x\"]\n";
	let project = load_list(&[
		(
			FILE_NAME,
			"extend = [\"a.toml\"]\n[check.pattern]\nenable = false\n[check.x]\nenable = false\n",
		),
		("a.toml", shared),
	])
	.unwrap();
	assert_eq!(name_list(&project), [""; 0]);
	assert_eq!(project.disabled_list, ["pattern", "x"]);
	assert_eq!(
		project.warning_list,
		["no check to run: 'enable = false' turns every check off"]
	);
}

#[test]
fn check_listed_in_a_later_file_is_enabled_again() {
	let shared = "[check.newline]\nenable = false\nhint = \"a\"\n[check.x]\ncommand = [\"a\"]\n";
	let listed = load_list(&[
		(FILE_NAME, "extend = [\"a.toml\"]\npreset = [\"newline\"]\n"),
		("a.toml", shared),
	])
	.unwrap();
	assert_eq!(name_list(&listed), ["newline", "x"]);
	assert_eq!(check_of(&listed, "newline").hint.as_deref(), Some("a"));
	let between = load_list(&[
		(FILE_NAME, "extend = [\"b.toml\", \"a.toml\"]\n"),
		("a.toml", shared),
		("b.toml", "preset = [\"newline\"]\n"),
	])
	.unwrap();
	assert_eq!(name_list(&between), ["x"]);
}

#[test]
fn check_listed_and_disabled_in_1_file_stays_disabled() {
	for text in [
		"preset = [\"newline\"]\n[check.newline]\nenable = false\n",
		"check = { newline = { enable = false } }\npreset = [\"newline\"]\n",
	] {
		assert_eq!(name_list(&project(text)), [""; 0], "{text}");
	}
}

#[test]
fn wrong_pattern_of_a_policy_is_shown_at_its_place() {
	let error = |text: &'static str| {
		load(Path::new(FILE_NAME), &|_| Ok(Some(text.to_owned())))
			.unwrap_err()
			.to_string()
	};
	assert_eq!(
		error("[check.pattern]\npattern = \"(\"\n"),
		"check.toml:2:11: key 'pattern': invalid regex: unclosed group"
	);
	assert_eq!(
		error("[check.commit-message]\npattern = \"(\"\n"),
		"check.toml:2:11: key 'pattern': invalid regex: unclosed group"
	);
}

#[test]
fn error_names_the_extended_file() {
	assert_eq!(
		failure_of(&[
			(FILE_NAME, "extend = [\"dx/a.toml\"]\n"),
			("dx/a.toml", "\n[check.x]\ncommand = 1\n")
		]),
		"dx/a.toml:3:11: key 'command' must be a list of strings, not an integer"
	);
}

#[test]
fn after_follows_the_graph() {
	let project = project(
		"preset = [\"newline\"]\n[check.b]\ncommand = [\"b\"]\nafter = [\"c\", \"newline\"]\n\
		[check.c]\ncommand = [\"c\"]\nafter = [\"newline\"]\n",
	);
	assert_eq!(check_of(&project, "b").after_list, ["c", "newline"]);
}

#[test]
fn example_of_the_manual_loads() {
	let project = project(
		"[check.scad]\ncommand = [\"scad-check\"]\nfile = [\"*.scad\"]\ninput = []\n\
		[check.module]\ncommand = [\"nix\", \"build\", \"--no-link\", \".#checks.x86_64-linux.module\"]\n\
		input = [\"*.nix\", \"flake.lock\"]\nstage = \"push\"\n\
		[check.format]\nformat = [\"treefmt\", \"--no-cache\"]\ninput = [\"treefmt.toml\"]\n",
	);
	assert_eq!(check_of(&project, "scad").unit, UnitRule::File);
	assert_eq!(check_of(&project, "module").unit, UnitRule::Project);
	assert_eq!(check_of(&project, "format").unit, UnitRule::File);
}

#[test]
fn whole_example_loads_with_the_real_presets() {
	let main = r#"
base = "main"
exclude = ["vendor/**"]
extend = ["dx/check/rust.toml"]
preset = ["nixfmt", "rustfmt", "typos"]
timeout = "10m"

[shell]
nix = true
attribute = "default"
input = ["dx/**"]

[hook]
fix = true

[check.shellcheck]
argument = ["--shell=bash", "--enable=all"]
exclude = ["nix/bench/**"]

[check.clippy-lib]
preset = "clippy"
argument = ["--workspace"]

[check.scad]
command = ["scad-check"]
file = ["*.scad"]
input = ["lib/**/*.scad"]
"#;
	let project = load(Path::new(FILE_NAME), &|path| {
		Ok(match path.to_str() {
			Some(FILE_NAME) => Some(main.to_owned()),
			Some("dx/check/rust.toml") => Some("[check.clippy]\nlane = \"own\"\n".to_owned()),
			Some("Cargo.toml") => Some("[package]\nedition = \"2024\"\n".to_owned()),
			_ => None,
		})
	})
	.unwrap();
	assert_eq!(
		name_list(&project),
		[
			"clippy",
			"nixfmt",
			"rustfmt",
			"typos",
			"shellcheck",
			"clippy-lib",
			"scad"
		]
	);
	assert_eq!(project.warning_list, [""; 0]);
}
