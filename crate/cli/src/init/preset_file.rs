use std::collections::BTreeSet;

use setting::{FileRule, Preset};
use toml::Value;

use super::file_choice::file_choice;
use super::file_tag::has_tag;
use super::tool_use::{ToolOrigin, ToolUse};

const EVERY_FILE: &str = "**";

pub(super) fn preset_file(tool: &ToolUse, found: &Preset) -> Option<Value> {
	if keeps_name(tool, found) {
		return (!tool.condition_list.is_empty()).then(|| file_choice(&[], &tool.condition_list));
	}
	let every_file = [EVERY_FILE.to_owned()];
	let name_list = if tool.file_list.is_empty() {
		&every_file
	} else {
		tool.file_list.as_slice()
	};
	Some(file_choice(name_list, &tool.condition_list))
}

fn judges_no_known_type_more(own: &BTreeSet<&str>, given: &BTreeSet<&str>) -> bool {
	own.difference(given).all(|name| !has_tag(name))
}

fn keeps_name(tool: &ToolUse, found: &Preset) -> bool {
	let own: BTreeSet<&str> = found.file.include.iter().copied().collect();
	let given: BTreeSet<&str> = tool.file_list.iter().map(String::as_str).collect();
	let is_known = tool.origin == ToolOrigin::KnownHook;
	let judges_no_other = found.program.is_none();
	if own.contains(EVERY_FILE) {
		return given.is_empty();
	}
	if tool.origin == ToolOrigin::Formatter {
		return given.is_empty() || given == own;
	}
	if given.is_empty() {
		return is_known || judges_no_other;
	}
	if given.is_subset(&own) {
		return is_known || given == own;
	}
	judges_no_other
		|| (tool.condition_list.is_empty()
			&& (is_known || judges_no_known_type_more(&own, &given))
			&& names_all(found, tool))
}

fn names_all(found: &Preset, tool: &ToolUse) -> bool {
	let name_list: Vec<String> = found
		.file
		.include
		.iter()
		.map(|&text| text.to_owned())
		.collect();
	FileRule::new(&name_list, &[])
		.is_ok_and(|own| tool.given_list.iter().all(|path| own.selects(path)))
}
