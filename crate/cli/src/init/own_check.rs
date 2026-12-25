use std::path::Path;

use toml::{Table, Value};

use super::command_line::{is_store_path, program_name};
use super::draft::{DraftCheck, check_name};
use super::repository_view::RepositoryView;
use super::tool_use::ToolUse;

const REWRITE_FLAG_LIST: [&str; 4] = ["--fix", "--in-place", "--inplace", "--write"];
const REWRITE_PROGRAM_LIST: [&str; 5] = ["alejandra", "black", "isort", "nixpkgs-fmt", "ormolu"];
const REWRITE_SHORT_FLAG_LIST: [(&str, &str); 5] = [
	("clang-format", "-i"),
	("gofmt", "-w"),
	("goimports", "-w"),
	("perl", "-i"),
	("sed", "-i"),
];
const VERIFY_FLAG_LIST: [&str; 4] = ["--check", "--check-only", "--diff", "-c"];

pub(crate) fn own_check(tool: &ToolUse, view: &RepositoryView) -> Result<DraftCheck, String> {
	let argv = tool
		.word_list
		.iter()
		.enumerate()
		.map(|(position, word)| usable_word(word, position == 0, view))
		.collect::<Result<Vec<_>, _>>()?;
	let program = argv.first().ok_or("it runs nothing")?;
	if !is_runnable(program, view) {
		return Err(format!(
			"its program {program} is not on the PATH here: add it to the dev shell"
		));
	}
	let rewrites = tool.rewrites || rewrites(&argv);
	if rewrites && !tool.takes_file {
		return Err("it writes files and names none: write a check that only judges".to_owned());
	}
	let mut check = DraftCheck::of(&check_name(&tool.subject));
	if tool.takes_file {
		check.set("input", input_list(&argv, view));
	}
	check.set(if rewrites { "format" } else { "command" }, argv);
	if tool.takes_file {
		check.set("file", every_or(&tool.file_list));
		if !tool.exclude_list.is_empty() {
			check.set("exclude", tool.exclude_list.clone());
		}
	}
	if !tool.env_list.is_empty() {
		let env: Table = tool
			.env_list
			.iter()
			.map(|(name, value)| (name.clone(), Value::from(value.clone())))
			.collect();
		check.set("env", env);
	}
	Ok(check)
}

fn every_or(file_list: &[String]) -> Vec<String> {
	if file_list.is_empty() {
		vec!["**".to_owned()]
	} else {
		file_list.to_vec()
	}
}

fn input_list(argv: &[String], view: &RepositoryView) -> Vec<String> {
	let program = argv.first().map_or("", |word| program_name(word));
	let is_named = |path: &str| {
		argv.iter().skip(1).any(|word| {
			let given = word
				.split_once('=')
				.map_or(word.as_str(), |(_, value)| value);
			given.strip_prefix("./").unwrap_or(given) == path
		})
	};
	let is_config = |path: &str| {
		let name = path.strip_prefix('.').unwrap_or(path);
		!path.contains('/')
			&& name
				.strip_prefix(program)
				.is_some_and(|rest| rest.starts_with(['.', 'r', '-']))
	};
	view.path_list
		.iter()
		.filter_map(|path| path.to_str())
		.filter(|path| is_named(path) || is_config(path))
		.map(str::to_owned)
		.collect()
}

fn is_runnable(program: &str, view: &RepositoryView) -> bool {
	if program.contains('/') {
		view.holds(Path::new(program.strip_prefix("./").unwrap_or(program)))
	} else {
		view.found_program(program).is_some()
	}
}

fn rewrites(argv: &[String]) -> bool {
	let holds = |flag_list: &[&str]| argv.iter().any(|word| flag_list.contains(&word.as_str()));
	let program = argv.first().map_or("", |word| program_name(word));
	let in_place = REWRITE_SHORT_FLAG_LIST
		.iter()
		.any(|&(name, flag)| name == program && holds(&[flag]));
	(REWRITE_PROGRAM_LIST.contains(&program) || in_place || holds(&REWRITE_FLAG_LIST))
		&& !holds(&VERIFY_FLAG_LIST)
}

fn usable_word(word: &str, is_program: bool, view: &RepositoryView) -> Result<String, String> {
	if !is_store_path(word) {
		return Ok(word.to_owned());
	}
	if let Some(path) = view.same_content(Path::new(word)).and_then(Path::to_str) {
		return Ok(if is_program {
			format!("./{path}")
		} else {
			path.to_owned()
		});
	}
	if is_program {
		return Ok(program_name(word).to_owned());
	}
	Err(format!("its argument {word} is only in the nix store"))
}
