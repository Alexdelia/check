use crate::entry::Entry;
use crate::pattern::is_negated;
use crate::value_reader::{only_negated, only_negated_error};
use crate::{PathRegex, SettingError};

const EXPECTED: &str = "a list of patterns";
const REGEX_HELP: &str = "write { regex = '^src/' }, in Python's syntax, searched in the path from the root of the repository";
const REGEX_KEY: &str = "regex";

#[derive(Clone, Debug, Default)]
pub(crate) struct PathChoice {
	pub glob_list: Vec<String>,
	pub regex_list: Vec<PathRegex>,
}

impl PathChoice {
	pub(crate) fn extend(&mut self, other: Self) {
		self.glob_list.extend(other.glob_list);
		self.regex_list.extend(other.regex_list);
	}

	pub(crate) const fn is_empty(&self) -> bool {
		self.glob_list.is_empty() && self.regex_list.is_empty()
	}

	pub(crate) fn is_plain(&self) -> bool {
		self.regex_list.is_empty() && !self.glob_list.iter().any(|text| is_negated(text))
	}

	pub(crate) fn of_exclude(entry: &Entry<'_>) -> Result<Self, SettingError> {
		let choice = Self::read(entry)?;
		if choice.takes_nothing() {
			return Err(only_negated_error(entry));
		}
		Ok(choice)
	}

	pub(crate) fn of_file(entry: &Entry<'_>) -> Result<Self, SettingError> {
		let choice = Self::read(entry)?;
		if only_negated(&choice.glob_list) {
			return Err(only_negated_error(entry));
		}
		if choice.is_empty() {
			return Err(entry
				.error(format!("key '{key}' must not be empty", key = entry.key))
				.with_help("write '**' for every file"));
		}
		Ok(choice)
	}

	pub(crate) fn read(entry: &Entry<'_>) -> Result<Self, SettingError> {
		let mut choice = Self::default();
		for element in entry.element_list(EXPECTED)? {
			if element.value.get_ref().is_table() {
				choice.regex_list.push(regex(&element)?);
			} else {
				choice.glob_list.push(element.glob()?);
			}
		}
		Ok(choice)
	}

	pub(crate) fn takes_nothing(&self) -> bool {
		self.regex_list.is_empty() && only_negated(&self.glob_list)
	}
}

impl From<Vec<String>> for PathChoice {
	fn from(glob_list: Vec<String>) -> Self {
		Self {
			glob_list,
			regex_list: Vec::new(),
		}
	}
}

fn regex(element: &Entry<'_>) -> Result<PathRegex, SettingError> {
	let key_list = element.table(EXPECTED)?;
	let [entry] = key_list.as_slice() else {
		return Err(element
			.error(format!(
				"a table in '{key}' holds 1 key, 'regex'",
				key = element.key
			))
			.with_help(REGEX_HELP));
	};
	if entry.key != REGEX_KEY {
		return Err(entry
			.key_error(format!(
				"unknown key '{found}' in '{key}', a table there holds 1 key, 'regex'",
				found = entry.key,
				key = element.key
			))
			.with_help(REGEX_HELP));
	}
	let place = entry.place();
	PathRegex::read(&entry.string()?)
		.map(|regex| regex.at(&place.line_text()))
		.map_err(|cause| {
			entry
				.error(format!("the regex {cause}"))
				.with_help(REGEX_HELP)
		})
}
