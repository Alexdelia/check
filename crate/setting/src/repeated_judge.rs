use crate::Check;
use crate::definition::rule_text;

const FORMAT_PRESET: &str = "biome-format";
const WHOLE_PRESET: &str = "biome";

pub(crate) fn repeated_judge_list(check_list: &[Check]) -> Vec<String> {
	let of_preset = |name: &'static str| {
		check_list
			.iter()
			.filter(move |check| check.preset.as_deref() == Some(name))
	};
	of_preset(FORMAT_PRESET)
		.filter_map(|format| {
			let whole = of_preset(WHOLE_PRESET).find(|whole| covers(whole, format))?;
			Some(format!(
				"'{format}' judges again what '{whole}' judges, format included: remove '{format}'",
				format = format.name,
				whole = whole.name
			))
		})
		.collect()
}

fn covers(whole: &Check, format: &Check) -> bool {
	whole.directory == format.directory && rule_text(&whole.file) == rule_text(&format.file)
}
