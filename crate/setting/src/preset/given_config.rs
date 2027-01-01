use std::path::{Component, Path, PathBuf};

use crate::ROOT_PLACEHOLDER;
use crate::check_value::CheckValue;
use crate::preset::preset_tool::PresetTool;
use crate::project_view::ProjectView;

const SHORT_LENGTH: usize = 2;
const VALUE_SIGN: char = '=';

pub(crate) fn is_given_config(
	tool: &PresetTool,
	value: &CheckValue,
	project: &ProjectView<'_>,
) -> bool {
	let argument_list = value.argument.as_deref().unwrap_or_default();
	value.config.is_some()
		|| argument_list.iter().any(|word| names_config(tool, word))
		|| argument_list
			.iter()
			.map(|word| {
				word.split_once(VALUE_SIGN)
					.map_or(&**word, |(_, given)| given)
			})
			.chain(value.env.values().map(String::as_str))
			.any(|text| is_in_project(text, project))
}

fn names_config(tool: &PresetTool, word: &str) -> bool {
	tool.config_flag
		.iter()
		.chain(&tool.config_word)
		.filter_map(|option| word.strip_prefix(option.as_str()).zip(Some(option)))
		.any(|(rest, option)| {
			rest.is_empty() || rest.starts_with(VALUE_SIGN) || option.len() == SHORT_LENGTH
		})
}

fn is_in_project(text: &str, project: &ProjectView<'_>) -> bool {
	let inside = text
		.strip_prefix(ROOT_PLACEHOLDER)
		.map_or(text, |rest| rest.trim_start_matches('/'));
	let path: PathBuf = Path::new(inside)
		.components()
		.filter(|part| *part != Component::CurDir)
		.collect();
	!path.as_os_str().is_empty()
		&& project
			.path_list()
			.iter()
			.any(|file| file.starts_with(&path))
}
