use std::ffi::OsStr;
use std::path::PathBuf;

use serde_json::Value as Json;
use toml::{Table, Value};

use crate::preset::extended_config::{Anchor, ExtendRule};
use crate::preset::jsonc::parsed;
use crate::preset::nearest_config::NearestConfig;
use crate::{PresetInput, PresetReach};

const DIRECTIVE: &str = "#:schema ";
const FILE_SCHEME: &str = "file://";
const MANIFEST_LIST: &[&str] = &["Cargo.toml", "pyproject.toml"];
const REFERENCE_KEY_LIST: &[&str] = &["$ref", "url"];
const SCHEME_END: &str = "://";
pub(super) const TOMBI_CONFIG: &[&str] = &[
	".config/.tombi.toml",
	".config/tombi.toml",
	".tombi.toml",
	"pyproject.toml",
	"tombi.toml",
];
const TOMBI_EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::Chain,
	name_list: TOMBI_CONFIG,
	named: named_by_tombi,
};
const TOML: &str = "toml";

pub(super) fn format_reach(input: &PresetInput<'_>) -> PresetReach {
	let is_unreadable = |config: &NearestConfig| {
		if config.path.extension() == Some(OsStr::new(TOML)) {
			config.text.parse::<Table>().is_err()
		} else {
			parsed(&config.text).is_none()
		}
	};
	if TOMBI_EXTEND
		.whole_list(&without_config(input))
		.iter()
		.any(is_unreadable)
	{
		PresetReach::every_file()
	} else {
		PresetReach::default()
	}
}

pub(super) fn lint_reach(input: &PresetInput<'_>) -> PresetReach {
	let reach = format_reach(input);
	if reach.input_list.is_empty() {
		PresetReach {
			input_list: MANIFEST_LIST.iter().map(|&name| name.to_owned()).collect(),
			..reach
		}
	} else {
		reach
	}
}

pub(super) fn schema_path_list(given: &PresetInput<'_>) -> Vec<PathBuf> {
	let input = &without_config(given);
	let judged_list = input
		.project
		.text_list(|path| path.extension() == Some(OsStr::new(TOML)))
		.into_iter()
		.filter(|(_, text)| directive_list(text).next().is_some())
		.map(|(path, text)| NearestConfig { path, text });
	let start_list = TOMBI_EXTEND
		.start_list(input)
		.into_iter()
		.chain(judged_list)
		.collect();
	TOMBI_EXTEND.path_list_from(input, start_list)
}

fn directive_list(text: &str) -> impl Iterator<Item = &str> {
	text.lines()
		.map(str::trim)
		.take_while(|line| line.is_empty() || line.starts_with('#'))
		.filter_map(|line| line.strip_prefix(DIRECTIVE))
		.map(str::trim)
}

fn local_name(name: &str) -> Option<String> {
	let path = name.strip_prefix(FILE_SCHEME).unwrap_or(name);
	let file = path.split('#').next().unwrap_or_default();
	(!file.is_empty() && !file.contains(SCHEME_END)).then(|| file.to_owned())
}

fn named_by_config(config: &Table) -> Vec<&str> {
	let schema_list = config.get("schemas").and_then(Value::as_array);
	let catalog = config
		.get("schema")
		.and_then(|schema| schema.get("catalog"));
	let catalog_list = catalog.and_then(|found| found.get("paths")?.as_array());
	let extended_list = config.get("extends").and_then(Value::as_array);
	schema_list
		.into_iter()
		.flatten()
		.chain(catalog)
		.filter_map(|holder| holder.get("path"))
		.chain(catalog_list.into_iter().flatten())
		.chain(extended_list.into_iter().flatten())
		.filter_map(Value::as_str)
		.collect()
}

fn named_by_tombi(text: &str) -> Vec<String> {
	let Ok(config) = text.parse::<Table>() else {
		return parsed(text).map_or_default(|schema| named_by_schema(&schema));
	};
	let shared = config
		.get("tool")
		.and_then(|tool| tool.get("tombi")?.as_table());
	[Some(&config), shared]
		.into_iter()
		.flatten()
		.flat_map(named_by_config)
		.chain(directive_list(text))
		.filter_map(local_name)
		.collect()
}

fn named_by_schema(schema: &Json) -> Vec<String> {
	match schema {
		Json::Array(list) => list.iter().flat_map(named_by_schema).collect(),
		Json::Object(map) => map
			.iter()
			.flat_map(|(key, inner)| match inner {
				Json::String(name) if REFERENCE_KEY_LIST.contains(&key.as_str()) => {
					local_name(name).into_iter().collect()
				}
				Json::Array(_)
				| Json::Bool(_)
				| Json::Null
				| Json::Number(_)
				| Json::Object(_)
				| Json::String(_) => named_by_schema(inner),
			})
			.collect(),
		Json::Bool(_) | Json::Null | Json::Number(_) | Json::String(_) => Vec::new(),
	}
}

const fn without_config<'input>(input: &PresetInput<'input>) -> PresetInput<'input> {
	PresetInput {
		config: None,
		..*input
	}
}
