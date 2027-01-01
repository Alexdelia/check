use toml::{Table, Value};

use crate::preset::extended_config::{Anchor, ExtendRule};

pub(super) const RUFF_EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::Config,
	name_list: &[".ruff.toml", "pyproject.toml", "ruff.toml"],
	named: extended_by_ruff,
};

fn extended_by_ruff(text: &str) -> Vec<String> {
	let Ok(config) = text.parse::<Table>() else {
		return Vec::new();
	};
	let shared = config.get("tool").and_then(|tool| tool.get("ruff"));
	[
		config.get("extend"),
		shared.and_then(|ruff| ruff.get("extend")),
	]
	.into_iter()
	.flatten()
	.filter_map(Value::as_str)
	.map(str::to_owned)
	.collect()
}
