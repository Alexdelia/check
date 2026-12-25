use std::path::Path;

use crate::preset::extended_config::is_named;
use crate::preset::nearest_config::NearestConfig;
use crate::{PresetInput, PresetReach};

const LONG_FLAG: &str = "--external-sources";
const LONG_FLAG_START: usize = 4;
pub(super) const RC_NAME_LIST: &[&str] = &[".shellcheckrc", "shellcheckrc"];
const SETTING: &str = "external-sources";
const SHORT_FLAG: char = 'x';
const VALUE_FLAG_LIST: [char; 9] = ['C', 'P', 'S', 'W', 'e', 'f', 'i', 'o', 's'];

pub(super) fn source_reach(input: &PresetInput<'_>) -> PresetReach {
	let is_followed = input
		.argument
		.is_some_and(|argument| argument.iter().any(|text| asks_for_source(text)))
		|| rc_allows_source(input);
	if is_followed {
		PresetReach::every_file()
	} else {
		PresetReach::default()
	}
}

fn allows_source(text: &str) -> bool {
	text.lines()
		.filter_map(|line| line.split('#').next())
		.flat_map(str::split_whitespace)
		.filter_map(|word| word.split_once('='))
		.any(|(key, value)| key == SETTING && value.trim_matches(['"', '\'']) == "true")
}

fn asks_for_source(argument: &str) -> bool {
	if argument.starts_with("--") {
		let flag = argument.split('=').next().unwrap_or(argument);
		return flag.len() >= LONG_FLAG_START && LONG_FLAG.starts_with(flag);
	}
	argument.strip_prefix('-').is_some_and(|letters| {
		letters
			.chars()
			.take_while(|letter| !VALUE_FLAG_LIST.contains(letter))
			.any(|letter| letter == SHORT_FLAG)
	})
}

fn rc_allows_source(input: &PresetInput<'_>) -> bool {
	if let Some(config) = input.config {
		return reads_allowing(input, config);
	}
	NearestConfig::list(input, RC_NAME_LIST).any(|config| allows_source(&config.text))
		|| input
			.project
			.path_list()
			.iter()
			.filter(|path| RC_NAME_LIST.iter().any(|name| is_named(path, name)))
			.any(|path| reads_allowing(input, path))
}

fn reads_allowing(input: &PresetInput<'_>, path: &Path) -> bool {
	(input.read)(path).is_some_and(|text| allows_source(&text))
}
