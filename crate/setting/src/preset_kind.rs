use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::entry::Entry;
use crate::{Kind, Preset, PresetInput, SettingError};

const PROBE_ARGUMENT: &str = "--check-probe";
const PROBE_CONFIG: &str = "check-probe";

pub(crate) type Read<'read> = &'read dyn Fn(&Path) -> io::Result<Option<String>>;

pub(crate) struct PresetKind<'text> {
	directory: PathBuf,
	option_map: BTreeMap<String, toml::Value>,
	preset: &'text Preset,
	read: Read<'text>,
}

impl<'text> PresetKind<'text> {
	pub(crate) fn build(
		&self,
		table: &CheckTable<'_>,
		value: &CheckValue,
	) -> Result<Kind, SettingError> {
		let failure = RefCell::new(None);
		let read = |path: &Path| {
			(self.read)(path).unwrap_or_else(|error| {
				drop(failure.borrow_mut().replace(format!(
					"cannot read '{path}': {error}",
					path = path.display()
				)));
				None
			})
		};
		let built = self.kind(value.argument.as_deref(), value.config.as_deref(), &read);
		if let Some(cause) = failure.into_inner() {
			return Err(table.place.error(cause));
		}
		let kind = built.map_err(|cause| cause_error(table, &cause))?;
		self.verify_argument(table)?;
		self.verify_config(table, value)?;
		Ok(kind)
	}

	fn kind(
		&self,
		argument: Option<&[String]>,
		config: Option<&Path>,
		read: &dyn Fn(&Path) -> Option<String>,
	) -> Result<Kind, String> {
		(self.preset.build)(&PresetInput {
			argument,
			config,
			directory: &self.directory,
			option_map: &self.option_map,
			read,
		})
	}

	pub(crate) fn new(
		preset: &'text Preset,
		table: &CheckTable<'_>,
		value: &CheckValue,
		read: Read<'text>,
	) -> Result<Self, SettingError> {
		Ok(Self {
			directory: value.directory.clone().unwrap_or_default(),
			option_map: table
				.entry_map
				.values()
				.filter(|entry| preset.option.contains(&entry.key))
				.map(|entry| Ok((entry.key.to_owned(), entry.plain_value()?)))
				.collect::<Result<_, SettingError>>()?,
			preset,
			read,
		})
	}

	fn probe(&self, argument: Option<&[String]>, config: Option<&Path>) -> bool {
		let read = |path: &Path| (self.read)(path).ok().flatten();
		self.kind(argument, config, &read) != self.kind(None, None, &read)
	}

	fn verify_argument(&self, table: &CheckTable<'_>) -> Result<(), SettingError> {
		let Some(entry) = table.entry_map.get("argument") else {
			return Ok(());
		};
		if self.probe(Some(&[PROBE_ARGUMENT.to_owned()]), None) {
			return Ok(());
		}
		Err(entry.key_error(format!(
			"preset '{name}' takes no 'argument'",
			name = self.preset.name
		)))
	}

	fn verify_config(
		&self,
		table: &CheckTable<'_>,
		value: &CheckValue,
	) -> Result<(), SettingError> {
		let (Some(entry), Some(path)) = (table.entry_map.get("config"), value.config.as_deref())
		else {
			return Ok(());
		};
		if !self.probe(None, Some(Path::new(PROBE_CONFIG))) {
			return Err(entry.key_error(format!(
				"preset '{name}' takes no 'config'",
				name = self.preset.name
			)));
		}
		match (self.read)(path) {
			Ok(None) => Err(entry.error(format!(
				"file '{path}' does not exist",
				path = path.display()
			))),
			Err(error) if error.kind() != io::ErrorKind::InvalidData => Err(entry.error(format!(
				"cannot read '{path}': {error}",
				path = path.display()
			))),
			Ok(Some(_)) | Err(_) => Ok(()),
		}
	}
}

fn cause_error(table: &CheckTable<'_>, cause: &str) -> SettingError {
	if table.entry_map.is_empty() {
		return table.place.error(cause).with_help(format!(
			"options of a preset are keys of its own table, [check.{name}]",
			name = table.name
		));
	}
	table
		.entry_map
		.values()
		.find(|entry| cause.contains(&format!("'{key}'", key = entry.key)))
		.map_or(table.place, Entry::place)
		.error(cause)
}
