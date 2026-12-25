use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use toml::Table;

use crate::PresetInput;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct NearestConfig {
	pub path: PathBuf,
	pub text: String,
}

impl NearestConfig {
	pub(super) fn find(input: &PresetInput<'_>, name_list: &[&str]) -> Option<Self> {
		Self::list(input, name_list).next()
	}

	pub(super) fn list(input: &PresetInput<'_>, name_list: &[&str]) -> impl Iterator<Item = Self> {
		input.directory.ancestors().filter_map(|directory| {
			name_list
				.iter()
				.find_map(|name| Self::read(input, &directory.join(name)))
		})
	}

	pub(super) fn read(input: &PresetInput<'_>, path: &Path) -> Option<Self> {
		(input.read)(path).map(|text| Self {
			path: path.to_path_buf(),
			text,
		})
	}

	pub(super) fn shaped<T>(&self) -> Result<T, String>
	where
		T: DeserializeOwned,
	{
		toml::from_str(&self.text).map_err(|error| {
			format!(
				"{path}:{line}: {message}",
				path = self.path.display(),
				line = line(&self.text, error.span().map_or(0, |span| span.start)),
				message = error.message(),
			)
		})
	}

	pub(super) fn table(&self) -> Result<Table, String> {
		self.shaped()
	}

	pub(super) fn used(input: &PresetInput<'_>, name_list: &[&str]) -> Option<Self> {
		input.config.map_or_else(
			|| Self::find(input, name_list),
			|path| Self::read(input, path),
		)
	}

	pub(super) fn verify<T>(input: &PresetInput<'_>, name_list: &[&str]) -> Result<(), String>
	where
		T: DeserializeOwned,
	{
		Self::used(input, name_list).map_or(Ok(()), |config| config.shaped::<T>().map(drop))
	}
}

fn line(text: &str, offset: usize) -> usize {
	text.bytes()
		.take(offset)
		.filter(|&byte| byte == b'\n')
		.count()
		.saturating_add(1)
}
