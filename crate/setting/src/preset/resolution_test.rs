use std::collections::BTreeSet;
use std::fmt::{Debug, Write as _};

use crate::definition::rule_text;
use crate::test_support::sample_load::{load_repository, shown};
use crate::{
	ArgvGroup, Check, CommandGroup, FILE_NAME, Kind, ToolCommand, ToolFormat, preset_list,
};

const FILE_LIST: &[(&str, &str)] = &[
	(
		".github/workflows/a.yml",
		"jobs:\n  a:\n    steps:\n      - run: source a.sh\n",
	),
	(".gitleaks.toml", "[extend]\npath = \"dx/leak.toml\"\n"),
	(".shellcheckrc", "external-sources=true\n"),
	(".yamllint", "extends: dx/base.yaml\n"),
	("Cargo.toml", "[workspace]\nmembers = [\"app\"]\n"),
	(
		"app/Cargo.toml",
		"[package]\nname = \"app\"\nedition = \"2021\"\nlicense-file = \"TERM\"\n",
	),
	("app/.hadolint.yaml", "ignored: []\n"),
	("app/.yamlfmt", ""),
	("app/TERM", ""),
	("app/src/lib.rs", "mod inner;\n"),
	("app/src/inner.rs", ""),
	("app/taplo.toml", "[formatting]\ncolumn_width = 20\n"),
	("biome.json", "{\"extends\": [\"./dx/web.json\"]}"),
	("deny.toml", "[bans.build]\ninclude-workspace = true\n"),
	("dx/base.yaml", "rules: {}\n"),
	("dx/given.toml", ""),
	("dx/leak.toml", ""),
	("dx/python.toml", ""),
	("dx/schema.json", "{}"),
	("dx/web.json", "{}"),
	(
		"old/Cargo.toml",
		"[package]\nname = \"old\"\nedition = \"2018\"\n",
	),
	("old/src/lib.rs", ""),
	("ruff.toml", "extend = \"dx/python.toml\"\n"),
	("rustfmt.toml", "ignore = [\"a.rs\"]\n"),
	("statix.toml", "disabled = []\n"),
	("tombi.toml", "[[schemas]]\npath = \"dx/schema.json\"\n"),
];

const OWN: &str = r#"
cache = "3h"
description = "own text"
env = { ONE = "1" }
hint = "own hint"
lane = "own"
pass_env = ["TWO"]
slot = 2
stage = "manual"
timeout = "3m"
"#;

const TUNED_LIST: &[(&str, &str)] = &[
	("argument", "argument = [\"--given\"]\n"),
	("config", "config = \"dx/given.toml\"\n"),
	("directory", "directory = \"app\"\n"),
	("exclude", "exclude = [\"old/\"]\n"),
	("file", "file = [\"*.own\"]\n"),
	("input", "input = [\"dx/**\", \"!*.md\"]\n"),
	("marker", "marker = \"Cargo.toml\"\n"),
	("network", "network = true\n"),
	("own", OWN),
	(
		"parser",
		"parser = \"gcc\"\nfinding_exit = [9]\nwarning_fails = false\n",
	),
	("program", "program = [\"extra\"]\n"),
	("fix", "fix = [\"own\", \"--fix\"]\n"),
	("variant", "variant = [[\"--one\"], [\"--two\"]]\n"),
];

const OPTION_LIST: &[(&str, &str)] = &[
	("ascii", "ascii = false\n"),
	("attribute", "attribute = [\"a\", \"b.c\"]\n"),
	("body", "body = true\n"),
	("edition", "edition = \"2018\"\n"),
	("function", "function = 90.5\n"),
	("limit", "limit = 7\n"),
	("line", "line = 80\n"),
	("lint", "lint = [\"--deny\", \"clippy::todo\"]\n"),
	("message", "message = \"no\"\n"),
	("pattern", "pattern = \"other\"\n"),
	("profile", "profile = \"ci\"\n"),
	("region", "region = 0\n"),
];

type Row = (&'static str, String);

fn added(row_list: &mut Vec<Row>, name: &'static str, value: &(impl Debug + Default + PartialEq)) {
	if *value != Default::default() {
		row_list.push((name, format!("{value:?}")));
	}
}

fn check_row_list(check: &Check) -> Vec<Row> {
	let mut row_list = vec![
		("cache", format!("{cache:?}", cache = check.cache)),
		("file", rule_text(&check.file)),
		("stage", format!("{stage:?}", stage = check.stage)),
		("unit", format!("{unit:?}", unit = check.unit)),
	];
	added(&mut row_list, "description", &check.description);
	added(&mut row_list, "directory", &check.directory);
	added(&mut row_list, "env", &check.env_map);
	added(&mut row_list, "folder", &check.folder_set);
	added(&mut row_list, "hint", &check.hint);
	added(&mut row_list, "input", &check.input.as_ref().map(rule_text));
	added(&mut row_list, "lane", &check.lane);
	added(&mut row_list, "network", &check.network);
	added(&mut row_list, "pass env", &check.pass_env_list);
	added(&mut row_list, "recorded", &check.recorded);
	added(&mut row_list, "slot", &check.slot);
	added(&mut row_list, "slot is fixed", &check.is_slot_fixed);
	added(&mut row_list, "start", &check.start);
	added(&mut row_list, "timeout", &check.timeout);
	row_list.extend(match &check.kind {
		Kind::Command(command) => command_row_list(command),
		Kind::Format(format) => format_row_list(format),
		Kind::Policy(policy) => vec![("policy", format!("{policy:?}"))],
		Kind::Test(rule) => vec![("test", format!("{rule:?}"))],
	});
	row_list
}

fn command_row_list(command: &ToolCommand) -> Vec<Row> {
	let group_text = |group: &CommandGroup| {
		format!(
			"{directory}: {argv} fix {fix:?}",
			argv = group.argv.join(" "),
			directory = group.directory.display(),
			fix = group.fix
		)
	};
	let group_list: Vec<String> = command.argv_group_list.iter().map(group_text).collect();
	let mut row_list = vec![("argv", command.argv.join(" "))];
	added(&mut row_list, "argv of a folder", &group_list);
	added(&mut row_list, "compiles", &command.compiles);
	added(&mut row_list, "config", &command.config_name_list);
	added(&mut row_list, "config path", &command.config_path_list);
	added(&mut row_list, "file argument", &command.file_argument);
	added(&mut row_list, "file limit", &command.file_limit);
	added(&mut row_list, "finding exit", &command.finding_exit_list);
	added(&mut row_list, "fix", &command.fix);
	added(&mut row_list, "home", &command.home_config_list);
	added(&mut row_list, "listing", &command.listing);
	added(
		&mut row_list,
		"optional program",
		&command.optional_program_list,
	);
	added(&mut row_list, "outside", &command.outside_list);
	added(&mut row_list, "package env", &command.package_env);
	added(&mut row_list, "parser", &command.parser);
	added(&mut row_list, "pass exit", &command.pass_exit_list);
	added(&mut row_list, "program", &command.program_list);
	added(&mut row_list, "rewritten", &command.rewritten_name_list);
	added(&mut row_list, "variant", &command.variant_list);
	added(&mut row_list, "warning fails", &command.warning_fails);
	row_list
}

fn format_row_list(format: &ToolFormat) -> Vec<Row> {
	let group_text = |group: &ArgvGroup| {
		format!(
			"{directory}: {argv} ask {ask:?}",
			argv = group.argv.join(" "),
			ask = group.ask_argv,
			directory = group.directory.display()
		)
	};
	let group_list: Vec<String> = format.argv_group_list.iter().map(group_text).collect();
	let mut row_list = vec![("argv", format.argv.join(" "))];
	added(&mut row_list, "argv of a folder", &group_list);
	added(&mut row_list, "ask", &format.ask_argv);
	added(&mut row_list, "beside", &format.beside);
	added(&mut row_list, "config", &format.config_name_list);
	added(&mut row_list, "config path", &format.config_path_list);
	added(&mut row_list, "home", &format.home_config_list);
	added(&mut row_list, "list", &format.list_argv);
	added(&mut row_list, "listing", &format.listing);
	added(&mut row_list, "program", &format.program_list);
	added(&mut row_list, "stdin", &format.stdin);
	row_list
}

fn required(name: &str) -> &'static str {
	match name {
		"nix-build" => "attribute = [\"default\"]\n",
		"pattern" => "pattern = \"todo\"\n",
		_ => "",
	}
}

fn resolved(name: &str, file_list: &[(&str, &str)], line: &str) -> Vec<Row> {
	let key = line.split(' ').next().unwrap_or_default();
	let needed = Some(required(name)).filter(|text| key.is_empty() || !text.starts_with(key));
	let text = format!(
		"[check.{name}]\n{needed}{line}",
		needed = needed.unwrap_or_default()
	);
	let list = [&[(FILE_NAME, text.as_str())], file_list].concat();
	match load_repository(&list) {
		Ok(project) => {
			let mut row_list: Vec<Row> =
				project.check_list.iter().flat_map(check_row_list).collect();
			added(&mut row_list, "warning", &project.warning_list);
			row_list
		}
		Err(error) => vec![("error", shown(&error).replace('\n', " "))],
	}
}

fn write_case(text: &mut String, title: &str, row_list: &[Row], known_list: &[Row]) {
	let gone_list: BTreeSet<&str> = known_list
		.iter()
		.map(|&(name, _)| name)
		.filter(|name| row_list.iter().all(|(other, _)| other != name))
		.collect();
	writeln!(text, "  {title}").unwrap();
	if row_list.iter().any(|&(name, _)| name == "error") {
		writeln!(text, "    {error}", error = row_list[0].1).unwrap();
		return;
	}
	for (name, value) in row_list.iter().filter(|row| !known_list.contains(row)) {
		writeln!(text, "    {name}: {value}").unwrap();
	}
	for name in gone_list {
		writeln!(text, "    {name}: gone").unwrap();
	}
}

#[test]
fn every_preset_resolves_to_the_same_check() {
	let mut name_list: Vec<&str> = preset_list().iter().map(|preset| preset.name).collect();
	name_list.sort_unstable();
	let mut text = String::new();
	for name in name_list {
		writeln!(text, "{name}").unwrap();
		let bare = resolved(name, &[], "");
		write_case(&mut text, "alone", &bare, &[]);
		let usual = resolved(name, FILE_LIST, "");
		write_case(&mut text, "in a project", &usual, &bare);
		for (title, line) in TUNED_LIST {
			write_case(&mut text, title, &resolved(name, FILE_LIST, line), &usual);
		}
		for (title, line) in OPTION_LIST {
			let row_list = resolved(name, FILE_LIST, line);
			let is_unknown = row_list[0].1.contains("no meaning");
			if !is_unknown {
				write_case(&mut text, title, &row_list, &usual);
			}
		}
	}

	insta::assert_snapshot!("preset_resolution", text);
}
