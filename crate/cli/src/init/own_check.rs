use std::path::Path;

use toml::{Table, Value};

use super::command_line::{is_store_path, program_name};
use super::draft::{DraftCheck, check_name};
use super::repository_view::RepositoryView;
use super::tool_use::ToolUse;
use super::writer::{CAUSE, Writer};

const EVERY_FILE: &str = "**";
const UNSET_START: &str = "PRE_COMMIT_";

pub(crate) fn own_check(tool: &ToolUse, view: &RepositoryView) -> Result<DraftCheck, String> {
	let argv = tool
		.word_list
		.iter()
		.enumerate()
		.map(|(position, word)| usable_word(word, position == 0, view))
		.collect::<Result<Vec<_>, _>>()?;
	if argv.is_empty() {
		return Err("it runs nothing".to_owned());
	}
	if let Some(name) = unset_variable(tool, view) {
		return Err(format!("it reads {name}, which check does not set"));
	}
	let (key, word_list) = judging(tool, argv, view)?;
	let mut check = DraftCheck::of(&check_name(&tool.subject));
	check.set(key, word_list);
	if tool.takes_file {
		check.set("file", every_or(&tool.file_list));
		check.set("input", every_or(&[]));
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
		vec![EVERY_FILE.to_owned()]
	} else {
		file_list.to_vec()
	}
}

pub(crate) fn missing_program(tool: &ToolUse, view: &RepositoryView) -> Option<String> {
	let word = tool.word_list.first()?;
	let program = usable_word(word, true, view).ok()?;
	let is_there = if program.contains('/') {
		view.holds(Path::new(program.strip_prefix("./").unwrap_or(&program)))
	} else {
		view.found_program(&program).is_some()
	};
	(!is_there).then_some(program)
}

fn judging(
	tool: &ToolUse,
	argv: Vec<String>,
	view: &RepositoryView,
) -> Result<(&'static str, Vec<String>), String> {
	let writer = Writer::find(&argv, view);
	if tool.takes_file && !writer.is_some_and(|known| known.is_by_folder()) {
		return Ok(match writer {
			Some(known) => ("format", known.quiet(&argv)),
			None if tool.rewrites => ("format", argv),
			None => ("command", argv),
		});
	}
	match writer {
		Some(known) => known
			.judging(&argv, view)
			.map(|judging| ("command", judging)),
		None if tool.rewrites => Err(CAUSE.to_owned()),
		None => Ok(("command", argv)),
	}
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

fn unset_variable(tool: &ToolUse, view: &RepositoryView) -> Option<String> {
	let script_list = tool.word_list.iter().filter_map(|word| {
		let path = Path::new(word.strip_prefix("./").unwrap_or(word));
		view.holds(path).then(|| view.text(path)).flatten()
	});
	tool.word_list
		.iter()
		.cloned()
		.chain(script_list)
		.find_map(|text| {
			let start = text.find(UNSET_START)?;
			let name: String = text
				.get(start..)?
				.chars()
				.take_while(|letter| letter.is_ascii_alphanumeric() || *letter == '_')
				.collect();
			tool.env_list
				.iter()
				.all(|(known, _)| *known != name)
				.then_some(name)
		})
}
