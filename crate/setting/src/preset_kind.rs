use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::entry::Entry;
use crate::preset_use::{uses_argument, uses_config};
use crate::project_view::ProjectView;
use crate::{Kind, Preset, PresetInput, PresetReach, SettingError};

type Reader<'read> = &'read dyn Fn(&Path) -> Option<String>;

pub(crate) struct PresetKind<'text> {
	directory: PathBuf,
	folder_set: BTreeSet<PathBuf>,
	option_map: BTreeMap<String, toml::Value>,
	preset: &'text Preset,
	project: &'text ProjectView<'text>,
	target: Option<Vec<String>>,
}

impl<'text> PresetKind<'text> {
	pub(crate) fn build(
		&self,
		table: &CheckTable<'_>,
		value: &CheckValue,
	) -> Result<(Kind, PresetReach), SettingError> {
		let failure = RefCell::new(None);
		let read = |path: &Path| {
			self.project.read(path).unwrap_or_else(|error| {
				drop(failure.borrow_mut().replace(format!(
					"cannot read '{path}': {error}",
					path = path.display()
				)));
				None
			})
		};
		let input = self.input(value.argument.as_deref(), value.config.as_deref(), &read);
		let built = self.preset.kind(&input);
		let reach = self.preset.reach(&input);
		if let Some(cause) = failure.into_inner() {
			return Err(table.place.error(cause));
		}
		let kind = built.map_err(|cause| cause_error(table, &cause))?;
		self.verify_argument(table)?;
		self.verify_config(table, value)?;
		Ok((kind, reach))
	}

	fn input<'input>(
		&'input self,
		argument: Option<&'input [String]>,
		config: Option<&'input Path>,
		read: Reader<'input>,
	) -> PresetInput<'input> {
		PresetInput {
			argument,
			config,
			directory: &self.directory,
			folder_set: &self.folder_set,
			option_map: &self.option_map,
			project: self.project,
			read,
			target: self.target.as_deref(),
		}
	}

	pub(crate) fn new(
		preset: &'text Preset,
		table: &CheckTable<'_>,
		value: &CheckValue,
		(project, folder_set): (&'text ProjectView<'text>, &BTreeSet<PathBuf>),
	) -> Result<Self, SettingError> {
		Ok(Self {
			directory: value.directory.clone().unwrap_or_default(),
			folder_set: folder_set.clone(),
			option_map: table
				.entry_map
				.values()
				.filter(|entry| preset.option.contains(&entry.key))
				.map(|entry| Ok((entry.key.to_owned(), entry.plain_value()?)))
				.collect::<Result<_, SettingError>>()?,
			preset,
			project,
			target: value.target.clone(),
		})
	}

	fn option_help(&self, key: &str) -> String {
		let option_list = self.preset.option;
		if option_list.is_empty() {
			format!("remove '{key}'")
		} else {
			format!(
				"remove '{key}', its own keys: {list}",
				list = option_list.join(", ")
			)
		}
	}

	fn reader(&self) -> impl Fn(&Path) -> Option<String> {
		|path| self.project.read(path).ok().flatten()
	}

	fn verify_argument(&self, table: &CheckTable<'_>) -> Result<(), SettingError> {
		let Some(entry) = table.entry_map.get("argument") else {
			return Ok(());
		};
		if uses_argument(self.preset, &self.input(None, None, &self.reader())) {
			return Ok(());
		}
		Err(entry
			.key_error(format!(
				"preset '{name}' takes no 'argument'",
				name = self.preset.name
			))
			.with_help(self.option_help("argument")))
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
		if !uses_config(self.preset, &self.input(None, None, &self.reader())) {
			return Err(entry
				.key_error(format!(
					"preset '{name}' takes no 'config'",
					name = self.preset.name
				))
				.with_help(self.option_help("config")));
		}
		match self.project.read(path) {
			Ok(None) => Err(entry.absent_file(path, self.project)),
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
