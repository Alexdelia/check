use toml::{Table, Value};

use crate::preset::extended_config::{Anchor, ExtendRule};

pub(super) const GITLEAKS_EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::Run,
	name_list: &[".gitleaks.toml"],
	named: extended_by_gitleaks,
};

fn extended_by_gitleaks(text: &str) -> Vec<String> {
	text.parse::<Table>()
		.ok()
		.and_then(|config| {
			config
				.get("extend")?
				.get("path")
				.and_then(Value::as_str)
				.map(str::to_owned)
		})
		.into_iter()
		.collect()
}
