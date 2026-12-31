use std::path::Path;

use setting::{Preset, PresetUnit, Project, Stage, preset};
use toml::{Table, Value};

use super::command_line::program_name;
use super::config_file::config_file;
use super::draft::{Draft, DraftCheck};
use super::file_choice::file_choice;
use super::own_check::{missing_program, own_check};
use super::repository_view::RepositoryView;
use super::tool_key::tool_key;
use super::tool_rule::ToolRule;
use super::tool_use::{ToolOrigin, ToolUse};

const COVERAGE: &str = "coverage";
const COVERAGE_KEY_LIST: [&str; 3] = ["function", "line", "region"];
const EDITION: &str = "edition";
const EVERY_FILE: &str = "**";
const INTERPRETER_LIST: [&str; 5] = ["bash", "node", "python", "python3", "sh"];
const MANIFEST: &str = "Cargo.toml";
const NEXTEST_CONFIG_VARIABLE: &str = "NEXTEST_CONFIG_FILE";
const NEXTEST_PROFILE_VARIABLE: &str = "NEXTEST_PROFILE";
const NIX: &str = "nix";
const TEST: &str = "test";

pub(crate) fn translate_tool(tool: &ToolUse, view: &RepositoryView, draft: &mut Draft) {
	let found = known_tool(&tool.word_list);
	let result = if let Some((start, rule)) = found {
		note_wrapper(tool, start, draft);
		by_rule(tool, start, rule, view, draft)
	} else if let Some(policy) = named_policy(tool) {
		note_stand_in(tool, policy, draft);
		put_preset(tool, policy, Table::new(), view, draft)
	} else {
		put_own(tool, view, draft)
	};
	if let Err(cause) = result {
		draft.leave_out(&tool.subject, cause);
	}
}

fn by_rule(
	tool: &ToolUse,
	start: usize,
	rule: &ToolRule,
	view: &RepositoryView,
	draft: &mut Draft,
) -> Result<(), String> {
	let given = tool
		.word_list
		.get(start.saturating_add(rule.word_list.len())..)
		.unwrap_or_default();
	let mut table = tool_key(rule, given, view)?;
	take_nextest_variable(tool, rule, view, &mut table)?;
	if is_edition_of_manifest(&table, view) {
		drop(table.remove(EDITION));
	}
	for &name in rule.preset_list {
		let Some(found) = preset(name) else {
			continue;
		};
		put_preset(tool, found, for_preset(name, &table, draft), view, draft)?;
	}
	Ok(())
}

fn for_preset(name: &str, table: &Table, draft: &Draft) -> Table {
	let mut own = table.clone();
	if name == "doctest" {
		own.retain(|key, _| key == "argument");
	}
	if name != COVERAGE {
		return own;
	}
	for key in COVERAGE_KEY_LIST {
		let _: &mut Value = own.entry(key).or_insert(Value::Integer(0));
	}
	own.retain(|key, value| !(COVERAGE_KEY_LIST.contains(&key) && value.as_integer() == Some(100)));
	if let Some(config) = draft
		.check_list
		.iter()
		.find(|check| check.name == TEST)
		.and_then(|check| check.table.get("config"))
	{
		let _: &mut Value = own.entry("config").or_insert_with(|| config.clone());
	}
	own
}

fn is_edition_of_manifest(table: &Table, view: &RepositoryView) -> bool {
	let Some(edition) = table.get(EDITION).and_then(Value::as_str) else {
		return false;
	};
	view.text(Path::new(MANIFEST))
		.is_some_and(|text| text.contains(&format!("{EDITION} = \"{edition}\"")))
}

fn known_tool(word_list: &[String]) -> Option<(usize, &'static ToolRule)> {
	let runs_script = word_list
		.first()
		.is_some_and(|word| INTERPRETER_LIST.contains(&program_name(word)));
	let reach = if runs_script { 1 } else { word_list.len() };
	(0..reach).find_map(|start| Some((start, ToolRule::find(word_list.get(start..)?)?)))
}

fn named_policy(tool: &ToolUse) -> Option<&'static Preset> {
	let program = tool.word_list.first().map(|word| program_name(word))?;
	let name = program
		.strip_suffix(".bash")
		.or_else(|| program.strip_suffix(".sh"))
		.unwrap_or(program);
	preset(name).filter(|found| found.program.is_none())
}

fn note_stand_in(tool: &ToolUse, policy: &Preset, draft: &mut Draft) {
	let is_script = tool
		.word_list
		.first()
		.is_some_and(|word| word.contains('/'));
	if is_script {
		draft.stand_in_list.push(policy.name.to_owned());
	}
}

pub(super) fn note_wrapper(tool: &ToolUse, start: usize, draft: &mut Draft) {
	let wrapper = tool
		.word_list
		.first()
		.filter(|_| start > 0)
		.map(|word| program_name(word))
		.filter(|name| *name != NIX);
	if let Some(name) = wrapper {
		draft.note(name, "wrapper not kept, check runs the tool itself");
	}
}

fn put_own(tool: &ToolUse, view: &RepositoryView, draft: &mut Draft) -> Result<(), String> {
	let check = own_check(tool, view)?;
	let name = check.name.clone();
	let program_list = missing_program(tool, view).into_iter().collect();
	put_valid(tool, None, check, view, draft)?;
	draft.miss(&name, program_list);
	Ok(())
}

fn preset_file(tool: &ToolUse, found: &Preset) -> Option<Value> {
	let judges_every_file = found.file.include.contains(&EVERY_FILE);
	let is_default = is_default(tool, found) || (tool.file_list.is_empty() && judges_every_file);
	if tool.condition_list.is_empty() {
		tool.file().filter(|_| !is_default)
	} else if is_default {
		Some(file_choice(&[], &tool.condition_list))
	} else if tool.file_list.is_empty() && tool.origin == ToolOrigin::Hook {
		Some(file_choice(&[EVERY_FILE.to_owned()], &tool.condition_list))
	} else {
		tool.file()
	}
}

pub(super) fn put_preset(
	tool: &ToolUse,
	found: &Preset,
	table: Table,
	view: &RepositoryView,
	draft: &mut Draft,
) -> Result<(), String> {
	let mut check = DraftCheck::of(found.name);
	check.table = table;
	if found.unit == PresetUnit::File {
		if let Some(file) = preset_file(tool, found) {
			check.set("file", file);
		}
		if let Some(exclude) = tool.exclude() {
			check.set("exclude", exclude);
		}
	}
	let program_list = view.missing_program_list(found.program, &check.text());
	put_valid(tool, Some(found), check, view, draft)?;
	draft.miss(found.name, program_list);
	Ok(())
}

pub(super) fn put_valid(
	tool: &ToolUse,
	found: Option<&Preset>,
	mut check: DraftCheck,
	view: &RepositoryView,
	draft: &mut Draft,
) -> Result<(), String> {
	let own_default = if check.table.contains_key("file") {
		Stage::Commit
	} else {
		Stage::Push
	};
	let default = found.map_or(own_default, |preset| preset.stage);
	if let Some(stage) = tool.stage.filter(|stage| *stage != default) {
		check.set("stage", stage_name(stage));
	}
	let project = view
		.loaded(&check.text())
		.map_err(|error| format!("check refuses it: {message}", message = error.message))?;
	if project.check_list.is_empty() {
		return Err("check has nothing to run for it".to_owned());
	}
	let script_list = unjudged_script_list(tool, &project, view);
	if check.table.contains_key("file") && !script_list.is_empty() {
		draft.note(
			&tool.subject,
			format!(
				"scripts without extension are not judged, add them to its `file`: {list}",
				list = script_list.join(", ")
			),
		);
	}
	draft.put(&tool.subject, check);
	Ok(())
}

fn is_default(tool: &ToolUse, found: &Preset) -> bool {
	let include_list = found.file.include;
	let covers = !include_list.is_empty()
		&& include_list
			.iter()
			.all(|glob| tool.file_list.iter().any(|given| given == glob));
	if tool.origin != ToolOrigin::Formatter && covers {
		return true;
	}
	let mut given: Vec<&str> = tool.file_list.iter().map(String::as_str).collect();
	let mut known = found.file.include.to_vec();
	given.sort_unstable();
	known.sort_unstable();
	given == known
}

const fn stage_name(stage: Stage) -> &'static str {
	match stage {
		Stage::Commit => "commit",
		Stage::Manual => "manual",
		Stage::Message => "message",
		Stage::Push => "push",
	}
}

fn take_nextest_variable(
	tool: &ToolUse,
	rule: &ToolRule,
	view: &RepositoryView,
	table: &mut Table,
) -> Result<(), String> {
	for (name, value) in &tool.env_list {
		let takes_profile = rule.option_list.iter().any(|&(_, key)| key == "profile");
		let (key, given) = match name.as_str() {
			NEXTEST_PROFILE_VARIABLE if takes_profile => ("profile", Some(value.clone())),
			NEXTEST_CONFIG_VARIABLE if takes_profile => ("config", config_file(view, value)?),
			_ => return Err(format!("its variable {name} has no place in a preset")),
		};
		if let Some(text) = given {
			let _: &mut Value = table.entry(key).or_insert(Value::String(text));
		}
	}
	Ok(())
}

fn unjudged_script_list<'tool>(
	tool: &'tool ToolUse,
	project: &Project,
	view: &RepositoryView,
) -> Vec<&'tool str> {
	let is_judged = |script: &str| {
		let path = Path::new(script);
		project.check_list.iter().any(|check| {
			check.file.selects(path)
				|| (check.file.needs_shebang(path, true)
					&& view
						.first_line(path)
						.is_some_and(|line| check.file.shebang_selects(&line)))
		})
	};
	tool.script_list
		.iter()
		.map(String::as_str)
		.filter(|script| !is_judged(script))
		.collect()
}
