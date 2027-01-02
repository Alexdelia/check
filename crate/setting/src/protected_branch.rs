use std::path::Path;

use crate::entry::Entry;
use crate::value_reader::{name_list, only_negated, only_negated_error};
use crate::{FileRule, HookSetting, SettingError};

const FOLDER_END: char = '/';
const NEGATION: char = '!';
const SIGN_LIST: [char; 5] = ['*', '?', '[', '\\', '{'];

impl HookSetting {
	#[must_use]
	pub fn protects(&self, branch: &str) -> bool {
		let (pattern_list, name_list): (Vec<String>, Vec<String>) = self
			.protect_list
			.iter()
			.cloned()
			.partition(|text| is_pattern(text));
		name_list.iter().any(|name| name == branch)
			|| (!pattern_list.is_empty()
				&& FileRule::new(&pattern_list, &[])
					.is_ok_and(|rule| rule.selects(Path::new(branch))))
	}
}

pub(crate) fn protect_list(entry: &Entry<'_>) -> Result<Vec<String>, SettingError> {
	let branch_list = name_list(entry)?;
	if only_negated(&branch_list) {
		return Err(only_negated_error(entry));
	}
	for element in entry.element_list("a list of names")? {
		let text = element.text()?;
		if is_pattern(&text) {
			drop(FileRule::new(&[text], &[]).map_err(|cause| element.error(cause))?);
		}
	}
	Ok(branch_list)
}

fn is_pattern(text: &str) -> bool {
	text.starts_with(NEGATION) || text.ends_with(FOLDER_END) || text.contains(SIGN_LIST)
}
