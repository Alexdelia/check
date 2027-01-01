use std::path::Path;

use serde_json::Value;

use crate::preset::extended_config::{Anchor, ExtendRule};
use crate::preset::jsonc::{parsed, text_list, value_list};

const CONFIG_KIND_LIST: &[&str] = &["json", "jsonc"];
pub(super) const BIOME_EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::Chain,
	name_list: &[".biome.json", ".biome.jsonc", "biome.json", "biome.jsonc"],
	named: extended_name_list,
};
const PATH_START_LIST: [char; 2] = ['.', '/'];

fn extended_name_list(text: &str) -> Vec<String> {
	let Some(config) = parsed(text) else {
		return Vec::new();
	};
	extended_list(&config)
		.chain(plugin_list(&config))
		.map(str::to_owned)
		.collect()
}

pub(super) fn extends_a_package(config: &Value) -> bool {
	extended_list(config).any(|name| {
		let is_file = Path::new(name)
			.extension()
			.is_some_and(|kind| CONFIG_KIND_LIST.iter().any(|known| kind == *known));
		!name.starts_with(PATH_START_LIST) && !is_file
	})
}

fn extended_list(config: &Value) -> impl Iterator<Item = &str> {
	text_list(config.get("extends"))
}

fn plugin_list(config: &Value) -> Vec<&str> {
	let own = value_list(config.get("plugins"))
		.filter_map(|plugin| plugin.as_str().or_else(|| plugin.get("path")?.as_str()));
	let overridden = value_list(config.get("overrides")).flat_map(plugin_list);
	own.chain(overridden).collect()
}
