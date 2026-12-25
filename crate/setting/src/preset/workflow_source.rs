use regex::Regex;

use crate::{FileRule, PresetInput, PresetReach};

const SOURCE: &str = r#"(?m)(?:^|[\s;&|({'"])(?:\.|source)[ \t]+[^\s;&|]"#;

pub(super) fn source_reach(input: &PresetInput<'_>, include_list: &[&str]) -> PresetReach {
	let include: Vec<String> = include_list.iter().map(|&text| text.to_owned()).collect();
	let (Ok(rule), Ok(pattern)) = (FileRule::new(&include, &[]), Regex::new(SOURCE)) else {
		return PresetReach::every_file();
	};
	let sources_a_file = || {
		input
			.project
			.text_list(|path| rule.selects(path))
			.iter()
			.any(|(_, text)| pattern.is_match(text))
	};
	if !input.project.is_listed() || sources_a_file() {
		PresetReach::every_file()
	} else {
		PresetReach::default()
	}
}
