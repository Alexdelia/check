use std::path::Path;
use std::time::Duration;

use finding::Parser;

use crate::folder_choice::marked_by;
use crate::test_support::sample_load::{command_of, only_check, project};
use crate::{
	CacheRule, Check, DirectoryRule, FileArgument, Kind, Stage, ToolFormat, UnitFolder, UnitRule,
};

fn argv(text: &str) -> Vec<String> {
	command_of(only_check(text)).argv
}

fn reads(check: &Check, path: &str) -> bool {
	check.input.as_ref().unwrap().selects(Path::new(path))
}

#[test]
fn command_with_file_judges_each_file_at_commit() {
	let check = only_check(
		"[check.scad]\ncommand = [\"scad-check\"]\nfile = [\"*.scad\"]\ninput = [\"lib/**\", \"own/**\"]\nexclude = [\"own\"]\n",
	);
	assert_eq!(check.unit, UnitRule::File);
	assert_eq!(check.stage, Stage::Commit);
	assert_eq!(check.preset, None);
	assert_eq!(check.cache, CacheRule::Content);
	assert_eq!(check.timeout, Some(Duration::from_mins(9)));
	assert!(check.file.selects(Path::new("a/b.scad")));
	assert!(!check.file.selects(Path::new("own/b.scad")));
	assert!(reads(&check, "lib/a"));
	assert!(reads(&check, "own/a"));
	let command = command_of(check);
	assert_eq!(command.file_argument, FileArgument::Append);
	assert_eq!(command.file_limit, Some(1));
	assert_eq!(command.pass_exit_list, [0_i32]);
	assert_eq!(command.finding_exit_list, [0_i32; 0]);
	assert_eq!(command.parser, Parser::Guess);
	assert!(!command.warning_fails);
}

#[test]
fn command_without_file_judges_the_project_at_push() {
	let check =
		only_check("exclude = [\"vendor\"]\n[check.x]\ncommand = [\"x\"]\ninput = [\"!*.md\"]\n");
	assert_eq!(check.unit, UnitRule::Project);
	assert_eq!(check.stage, Stage::Push);
	assert!(reads(&check, "a/b"));
	assert!(reads(&check, "vendor/b"));
	assert!(!reads(&check, "a/b.md"));
	assert!(!check.file.selects(Path::new("a/b")));
	assert_eq!(command_of(check).file_argument, FileArgument::Unused);
	let narrow = only_check("[check.x]\ncommand = [\"x\"]\ninput = [\"*.nix\"]\n");
	assert!(reads(&narrow, "a/b.nix"));
	assert!(!reads(&narrow, "a/b"));
}

#[test]
fn placeholder_decides_where_files_go() {
	let whole = command_of(only_check(
		"[check.x]\ncommand = [\"x\", \"{file}\", \"--root={root}\"]\nfile = [\"*\"]\ninput = []\nbatch = true\n",
	));
	assert_eq!(whole.file_argument, FileArgument::Placeholder);
	assert_eq!(whole.file_limit, None);
	let inside = command_of(only_check(
		"[check.x]\ncommand = [\"x\", \"--path={file}\"]\nfile = [\"*\"]\ninput = []\n",
	));
	assert_eq!(inside.file_argument, FileArgument::Placeholder);
	assert_eq!(inside.file_limit, Some(1));
	let program = command_of(only_check(
		"[check.x]\ncommand = [\"{file}\", \"--test\"]\nfile = [\"*\"]\ninput = []\n",
	));
	assert_eq!(program.file_limit, Some(1));
	let repair = command_of(only_check(
		"[check.x]\ncommand = [\"x\"]\nfix = [\"y\", \"--to={file}\"]\nfile = [\"*\"]\ninput = []\n",
	));
	assert_eq!(repair.fix.unwrap(), ["y", "--to={file}"]);
	assert_eq!(repair.file_limit, Some(1));
}

#[test]
fn text_in_braces_that_is_no_placeholder_is_kept() {
	assert_eq!(
		argv("[check.x]\ncommand = [\"x\", \"{line}:{message}\", \"HEAD@{1}\", \"{\"]\n"),
		["x", "{line}:{message}", "HEAD@{1}", "{"]
	);
}

#[test]
fn format_takes_every_file_by_default() {
	let check =
		only_check("[check.x]\nformat = [\"treefmt\"]\ninput = []\nprogram = [\"nixfmt\"]\n");
	assert_eq!(check.unit, UnitRule::File);
	assert_eq!(check.stage, Stage::Commit);
	assert!(check.file.selects(Path::new("a/b")));
	assert_eq!(
		check.kind,
		Kind::Format(ToolFormat {
			argv: vec!["treefmt".to_owned()],
			program_list: vec!["nixfmt".to_owned()],
			..ToolFormat::default()
		})
	);
}

#[test]
fn marker_runs_once_per_directory() {
	let check = only_check(
		"[check.x]\ncommand = [\"npm\", \"test\"]\nmarker = \"package.json\"\ninput = [\"*.js\"]\n",
	);
	assert_eq!(
		check.unit,
		UnitRule::Directory(UnitFolder {
			marker_list: marked_by("package.json"),
			rule: DirectoryRule::Nearest,
		})
	);
	assert_eq!(check.stage, Stage::Push);
	assert!(reads(&check, "a/b.js"));
	assert!(!reads(&check, "a/b.c"));
	assert_eq!(command_of(check).file_argument, FileArgument::Unused);
}

#[test]
fn variant_goes_before_the_files() {
	let tail = "variant = [[\"-a\"], []]\n";
	assert_eq!(
		argv(&format!("[check.x]\ncommand = [\"x\", \"-b\"]\n{tail}")),
		["x", "-b", "{variant}"]
	);
	assert_eq!(
		argv(&format!(
			"[check.x]\ncommand = [\"x\", \"{{file}}\", \"-b\"]\nfile = [\"*\"]\ninput = []\n{tail}"
		)),
		["x", "{variant}", "{file}", "-b"]
	);
	assert_eq!(
		argv(&format!(
			"[check.x]\ncommand = [\"{{file}}\"]\nfile = [\"*\"]\ninput = []\n{tail}"
		)),
		["{file}", "{variant}"]
	);
	assert_eq!(
		argv(&format!(
			"[check.x]\ncommand = [\"x\", \"{{variant}}\", \"-b\"]\n{tail}"
		)),
		["x", "{variant}", "-b"]
	);
	assert_eq!(
		argv(&format!("[check.shell-lint]\n{tail}")),
		["shell-lint", "--json", "--strict", "{variant}", "--"]
	);
	let command = command_of(only_check(&format!("[check.suite]\n{tail}")));
	assert_eq!(command.variant_list, [vec!["-a".to_owned()], Vec::new()]);
	assert_eq!(
		command.argv,
		["cargo", "suite", "--workspace", "{variant}", "--", "--deny"]
	);
}

#[test]
fn pattern_parser() {
	let command = command_of(only_check(
		"[check.x]\ncommand = [\"x\"]\nparser = { pattern = '(?<message>.*)' }\n",
	));
	assert_eq!(command.parser, Parser::Pattern("(?<message>.*)".to_owned()));
}

#[test]
fn stage_order_is_the_order_of_a_day() {
	assert!(Stage::Commit < Stage::Push);
	assert!(Stage::Push < Stage::Manual);
	assert!(Stage::Manual < Stage::Message);
}

#[test]
fn check_is_dropped_by_enable() {
	let project = project(
		"[check.x]\ncommand = [\"x\"]\nenable = false\n[check.y]\ncommand = [\"y\"]\nenable = true\n",
	);
	assert_eq!(project.check_list.len(), 1);
	assert_eq!(project.check_list[0].name, "y");
}
