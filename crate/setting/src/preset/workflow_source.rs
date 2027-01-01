use regex::Regex;

use crate::preset::tool_argv::owned;
use crate::{FileRule, PresetFile, PresetInput, PresetReach};

const SOURCE: &str = r#"(?m)(?:^|[\s;&|({'"])(?:\.|source)[ \t]+[^\s;&|]"#;

pub(super) fn source_reach(file: &PresetFile, input: &PresetInput<'_>) -> PresetReach {
	let include = owned(file.include);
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
