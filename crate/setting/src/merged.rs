use std::collections::{BTreeMap, BTreeSet};

use toml::de::DeTable;

use crate::SettingError;
use crate::check_key::{CHECK_KEY_LIST, misplaced_key, unknown_key};
use crate::check_name::name_error;
use crate::check_table::CheckTable;
use crate::entry::Entry;
use crate::shell_table::{COMMAND_KEY, NIX_KEY, NIX_KEY_LIST, SHELL_KEY_LIST};
use crate::source::Source;

const HOOK_KEY_LIST: [&str; 1] = ["fix"];
const TOP_KEY_LIST: [&str; 9] = [
	"base",
	"check",
	"exclude",
	"extend",
	"hook",
	"minimum_version",
	"preset",
	"shell",
	"timeout",
];

#[derive(Debug, Default)]
pub(crate) struct Merged<'text> {
	pub base: Option<Entry<'text>>,
	pub check_list: Vec<CheckTable<'text>>,
	pub exclude_list: Vec<Entry<'text>>,
	pub hook_map: BTreeMap<&'text str, Entry<'text>>,
	pub shell_map: BTreeMap<&'text str, Entry<'text>>,
	pub timeout: Option<Entry<'text>>,
}

impl<'text> Merged<'text> {
	pub(crate) fn add(
		&mut self,
		source: &'text Source,
		table: &'text DeTable<'text>,
	) -> Result<(), SettingError> {
		for entry in Entry::list_of(source, table) {
			match entry.key {
				"base" => self.base = Some(entry),
				"check" => self.add_table(&entry)?,
				"exclude" => self.exclude_list.push(entry),
				"extend" | "minimum_version" => {}
				"hook" => self.hook_map.extend(section(&entry, &HOOK_KEY_LIST)?),
				"preset" => self.add_preset_list(&entry)?,
				"shell" => self.add_shell(section(&entry, &SHELL_KEY_LIST)?),
				"timeout" => self.timeout = Some(entry),
				_ => return Err(unknown_top_key(&entry)),
			}
		}
		Ok(())
	}

	fn add_check(&mut self, table: CheckTable<'text>) {
		match self
			.check_list
			.iter_mut()
			.find(|known| known.name == table.name)
		{
			Some(known) => known.merge(table),
			None => self.check_list.push(table),
		}
	}

	fn add_preset_list(&mut self, entry: &Entry<'text>) -> Result<(), SettingError> {
		let mut seen = BTreeSet::new();
		for element in entry.element_list("a list of preset names")? {
			let name = element
				.value
				.get_ref()
				.as_str()
				.ok_or_else(|| element.expected("a preset name"))?;
			if !seen.insert(name) {
				return Err(element.error(format!("preset '{name}' is listed twice")));
			}
			let place = element.place();
			self.add_check(CheckTable::from_list(element, name, place));
		}
		Ok(())
	}

	fn add_shell(&mut self, entry_list: Vec<(&'text str, Entry<'text>)>) {
		let replaced_list: &[&str] = if entry_list.iter().any(|(key, _)| *key == COMMAND_KEY) {
			&NIX_KEY_LIST
		} else if entry_list.iter().any(|(key, _)| *key == NIX_KEY) {
			&[COMMAND_KEY]
		} else {
			&[]
		};
		self.shell_map.retain(|key, _| !replaced_list.contains(key));
		self.shell_map.extend(entry_list);
	}

	fn add_table(&mut self, entry: &Entry<'text>) -> Result<(), SettingError> {
		for inner in entry.table("a table, written [check.<name>]")? {
			if let Some(cause) = name_error(inner.key) {
				return Err(inner.key_error(cause));
			}
			self.add_check(CheckTable::from_entry(&inner)?);
		}
		Ok(())
	}
}

fn section<'text>(
	entry: &Entry<'text>,
	known_list: &[&str],
) -> Result<Vec<(&'text str, Entry<'text>)>, SettingError> {
	entry
		.table("a table")?
		.into_iter()
		.map(|inner| {
			if known_list.contains(&inner.key) {
				return Ok((inner.key, inner));
			}
			Err(if TOP_KEY_LIST.contains(&inner.key) {
				misplaced_key(
					&inner,
					format!(
						"'{key}' belongs to the top of the file, move it above the first [table]",
						key = inner.key
					),
				)
			} else {
				unknown_key(&inner, known_list)
			})
		})
		.collect()
}

fn unknown_top_key(entry: &Entry<'_>) -> SettingError {
	if CHECK_KEY_LIST.contains(&entry.key) {
		misplaced_key(
			entry,
			format!(
				"'{key}' belongs to a check, write it under [check.<name>]",
				key = entry.key
			),
		)
	} else {
		unknown_key(entry, &TOP_KEY_LIST)
	}
}
