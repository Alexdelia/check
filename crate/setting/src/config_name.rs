use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::config_table::ConfigTable;

const TABLE_SIGN: char = '#';

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ConfigName {
	pub path: PathBuf,
	pub table: Option<String>,
}

impl ConfigName {
	#[must_use]
	pub fn folder<'path>(&self, file: &'path Path) -> Option<&'path Path> {
		let last = self.path.file_name()?.as_bytes();
		(file.as_os_str().as_bytes().ends_with(last) && file.ends_with(&self.path))
			.then(|| file.ancestors().nth(self.path.components().count()))
			.flatten()
	}

	pub(crate) fn name(&self) -> &str {
		self.path.to_str().unwrap_or_default()
	}

	pub(crate) fn parse(text: &str) -> Self {
		let (name, table) = text
			.split_once(TABLE_SIGN)
			.map_or((text, None), |(name, table)| (name, Some(table)));
		Self {
			path: PathBuf::from(name),
			table: table.map(str::to_owned),
		}
	}

	pub(crate) fn table_in(&self, text: &str) -> ConfigTable {
		ConfigTable::read(&self.path, text, self.table.as_deref())
	}
}
