use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize as _;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};

use crate::SettingError;
use crate::duration_text::duration;
use crate::pattern::Pattern;
use crate::place::Place;
use crate::project_view::ProjectView;
use crate::repo_path::{repo_or_absolute_path, repo_path};
use crate::source::Source;

const DURATION_HELP: &str = "write a number and a unit: '90s', '10m', '24h', '7d'";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry<'text> {
	pub is_element: bool,
	pub key: &'text str,
	pub key_place: Place<'text>,
	pub value: &'text Spanned<DeValue<'text>>,
}

impl<'text> Entry<'text> {
	pub(crate) fn absent_file(&self, path: &Path, view: &ProjectView<'_>) -> SettingError {
		match view.absent_file(path) {
			None => self
				.error(format!(
					"file '{path}' does not exist",
					path = path.display()
				))
				.with_help("a path is relative to the repo root, or absolute"),
			Some(absent) => self.error(absent.message).with_help(absent.help),
		}
	}

	pub(crate) fn boolean(&self) -> Result<bool, SettingError> {
		self.value
			.get_ref()
			.as_bool()
			.ok_or_else(|| self.expected("true or false"))
	}

	pub(crate) fn duration(&self) -> Result<Duration, SettingError> {
		if !self.value.get_ref().is_str() {
			return Err(self
				.expected("a duration such as '10m'")
				.with_help(DURATION_HELP));
		}
		let text = self.string()?;
		duration(&text).ok_or_else(|| {
			self.error(format!(
				"key '{key}' holds '{text}', not a duration above zero",
				key = self.key
			))
			.with_help(DURATION_HELP)
		})
	}

	pub(crate) fn element_list(&self, expected: &str) -> Result<Vec<Self>, SettingError> {
		let list = self
			.value
			.get_ref()
			.as_array()
			.ok_or_else(|| self.not_list(expected))?;
		Ok(list
			.iter()
			.map(|value| Self {
				is_element: true,
				value,
				..*self
			})
			.collect())
	}

	pub(crate) fn error(&self, message: impl Into<String>) -> SettingError {
		self.place().error(message)
	}

	pub(crate) fn expected(&self, expected: &str) -> SettingError {
		let subject = if self.is_element {
			"each value of"
		} else {
			"key"
		};
		self.error(format!(
			"{subject} '{key}' must be {expected}, not {found}",
			key = self.key,
			found = self.type_name()
		))
	}

	pub(crate) fn filled_string_list(&self) -> Result<Vec<String>, SettingError> {
		let list = self.string_list()?;
		if list.is_empty() {
			return Err(self.error(format!("key '{key}' must not be empty", key = self.key)));
		}
		Ok(list)
	}

	pub(crate) fn glob(&self) -> Result<String, SettingError> {
		let text = self.string().map_err(|error| {
			if self.value.get_ref().is_table() {
				error.with_help(
					"a regex is for 'file' and 'exclude', write a pattern such as 'src/'",
				)
			} else {
				error
			}
		})?;
		drop(Pattern::parse(&text).map_err(|cause| self.error(cause))?);
		Ok(text)
	}

	pub(crate) fn glob_list(&self) -> Result<Vec<String>, SettingError> {
		self.pattern_list("a list of patterns")
	}

	pub(crate) fn integer(&self) -> Result<i64, SettingError> {
		self.value
			.get_ref()
			.as_integer()
			.and_then(|integer| i64::from_str_radix(integer.as_str(), integer.radix()).ok())
			.ok_or_else(|| self.expected("an integer"))
	}

	pub(crate) fn key_error(&self, message: impl Into<String>) -> SettingError {
		self.key_place.error(message)
	}

	pub(crate) fn list_of(source: &'text Source, table: &'text DeTable<'text>) -> Vec<Self> {
		let mut entry_list: Vec<Self> = table
			.iter()
			.map(|(key, value)| Self {
				is_element: false,
				key: key.get_ref(),
				key_place: source.place(key.span().start),
				value,
			})
			.collect();
		entry_list.sort_by_key(|entry| entry.key_place.offset);
		entry_list
	}

	fn not_list(&self, expected: &str) -> SettingError {
		let error = self.expected(expected);
		match self.value.get_ref().as_str() {
			Some(text) => error.with_help(format!(
				"write {key} = [{element}]",
				key = self.key,
				element = word_list(text)
			)),
			None => error,
		}
	}

	pub(crate) fn outside_path(&self, view: &ProjectView<'_>) -> Result<PathBuf, SettingError> {
		let path = repo_or_absolute_path(&self.string()?).map_err(|cause| self.error(cause))?;
		let own = path.is_absolute().then(|| view.own_path(&path)).flatten();
		match own {
			Some(relative) => Err(self
				.error(format!(
					"path '{path}' lies in this repository",
					path = path.display()
				))
				.with_help(format!(
					"write '{relative}', relative to the root",
					relative = relative.display()
				))),
			None => Ok(path),
		}
	}

	pub(crate) fn path(&self) -> Result<PathBuf, SettingError> {
		repo_path(&self.string()?).map_err(|cause| self.error(cause))
	}

	pub(crate) fn pattern_list(&self, expected: &str) -> Result<Vec<String>, SettingError> {
		self.element_list(expected)?
			.iter()
			.map(Self::glob)
			.collect()
	}

	pub(crate) fn place(&self) -> Place<'text> {
		self.key_place.source.place(self.value.span().start)
	}

	pub(crate) fn plain_value(&self) -> Result<toml::Value, SettingError> {
		toml::Value::deserialize(ValueDeserializer::from(self.value.clone()))
			.ok()
			.ok_or_else(|| {
				self.error(format!(
					"key '{key}' holds a number that is too large",
					key = self.key
				))
			})
	}

	pub(crate) fn string(&self) -> Result<String, SettingError> {
		let text = self
			.value
			.get_ref()
			.as_str()
			.ok_or_else(|| self.expected("a string"))?;
		if text.contains('\0') {
			return Err(self.error(format!("key '{key}' holds a zero byte", key = self.key)));
		}
		Ok(text.to_owned())
	}

	pub(crate) fn string_list(&self) -> Result<Vec<String>, SettingError> {
		self.element_list("a list of strings")?
			.iter()
			.map(Self::string)
			.collect()
	}

	pub(crate) fn table(&self, expected: &str) -> Result<Vec<Self>, SettingError> {
		self.value
			.get_ref()
			.as_table()
			.map(|table| Self::list_of(self.key_place.source, table))
			.ok_or_else(|| self.expected(expected))
	}

	pub(crate) fn text(&self) -> Result<String, SettingError> {
		let text = self.string()?;
		if text.trim().is_empty() {
			return Err(self.error(format!("key '{key}' must not be empty", key = self.key)));
		}
		Ok(text)
	}

	fn type_name(&self) -> &'static str {
		match *self.value.get_ref() {
			DeValue::String(_) => "a string",
			DeValue::Integer(_) => "an integer",
			DeValue::Float(_) => "a decimal number",
			DeValue::Boolean(_) => "a boolean",
			DeValue::Datetime(_) => "a date",
			DeValue::Array(_) => "a list",
			DeValue::Table(_) => "a table",
		}
	}
}

fn word_list(text: &str) -> String {
	text.split_whitespace()
		.map(|word| toml::Value::from(word).to_string())
		.collect::<Vec<_>>()
		.join(", ")
}
