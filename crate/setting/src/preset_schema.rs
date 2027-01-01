use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::key::{check_key_list, takes};
use crate::preset_use::{uses_argument, uses_config};
use crate::project_view::ProjectView;
use crate::{Preset, PresetInput, PresetUnit, preset_list};

const ORIGIN_LIST: [&str; 3] = ["command", "format", "preset"];

pub(crate) fn clash_map() -> BTreeMap<Vec<&'static str>, String> {
	let mut name_map = BTreeMap::new();
	for preset in preset_list() {
		let _: &mut String = name_map
			.entry(refused_list(preset))
			.or_insert_with(|| format!("clash-{name}", name = preset.name));
	}
	name_map
}

pub(crate) fn preset_clash(refused_list: &[&str]) -> Value {
	let origin_list: Vec<Value> = ORIGIN_LIST.iter().map(|name| required(name)).collect();
	json!({
		"if": { "not": { "anyOf": origin_list } },
		"then": none_of(&refused_list.iter().map(|name| refusal(name)).collect::<Vec<_>>()),
	})
}

pub(crate) fn refused_list(preset: &Preset) -> Vec<&'static str> {
	check_key_list()
		.into_iter()
		.filter(|name| !ORIGIN_LIST.contains(name))
		.filter(|name| !takes(preset.subject, name) || !fits_unit(preset.unit, name))
		.chain(unused_list(preset))
		.collect::<BTreeSet<_>>()
		.into_iter()
		.collect()
}

pub(crate) fn without<'name>(name_list: impl IntoIterator<Item = &'name str>) -> Value {
	none_of(&name_list.into_iter().map(required).collect::<Vec<_>>())
}

fn fits_unit(unit: PresetUnit, name: &str) -> bool {
	match unit {
		PresetUnit::File => name != "marker",
		PresetUnit::Folder => true,
		PresetUnit::Project => !matches!(name, "exclude" | "file"),
	}
}

fn none_of(refusal_list: &[Value]) -> Value {
	json!({ "not": { "anyOf": refusal_list } })
}

fn refusal(name: &str) -> Value {
	if name == "exclude" {
		json!({ "not": required("marker"), "required": [name] })
	} else {
		required(name)
	}
}

fn required(name: &str) -> Value {
	json!({ "required": [name] })
}

fn unused_list(preset: &Preset) -> Vec<&'static str> {
	let input = PresetInput {
		argument: None,
		config: None,
		directory: Path::new(""),
		folder_set: &BTreeSet::new(),
		option_map: &BTreeMap::new(),
		project: &ProjectView::new(&|_| Ok(None), None),
		read: &|_| None,
		target: None,
	};
	let needs_option = preset.kind(&input).is_err();
	let has_config_flag = preset
		.judge
		.tool()
		.is_some_and(|tool| tool.config_flag.is_some());
	[
		("argument", needs_option || uses_argument(preset, &input)),
		("config", has_config_flag || uses_config(preset, &input)),
	]
	.into_iter()
	.filter(|&(_, is_used)| !is_used)
	.map(|(name, _)| name)
	.collect()
}
