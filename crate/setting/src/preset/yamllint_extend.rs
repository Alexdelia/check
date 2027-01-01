use crate::preset::extended_config::{Anchor, ExtendRule};
use crate::preset::yaml_name::named_list;
use crate::{PresetInput, PresetReach};

const KEY_LIST: &[&str] = &["extends", "ignore-from-file"];
pub(super) const YAMLLINT_EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::Run,
	name_list: &[".yamllint", ".yamllint.yaml", ".yamllint.yml"],
	named: named_by_yamllint,
};

pub(super) fn yamllint_reach(input: &PresetInput<'_>) -> PresetReach {
	let is_strange = YAMLLINT_EXTEND.whole_list(input).iter().any(|config| {
		KEY_LIST
			.iter()
			.any(|key| named_list(&config.text, key).is_none())
	});
	if is_strange {
		PresetReach::every_file()
	} else {
		PresetReach::default()
	}
}

fn named_by_yamllint(text: &str) -> Vec<String> {
	KEY_LIST
		.iter()
		.filter_map(|key| named_list(text, key))
		.flatten()
		.collect()
}
