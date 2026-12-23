use crate::check_key::{CHECK_KEY_LIST, unknown_check_key, unknown_preset};
use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::closest::suggestion;
use crate::origin_conflict::reject_conflict;
use crate::{Preset, SettingError};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Origin<'text> {
	Command(&'text [String]),
	Format(&'text [String]),
	Preset(&'text Preset),
}

impl<'text> Origin<'text> {
	pub(crate) fn find(
		table: &CheckTable<'_>,
		value: &'text CheckValue,
		preset_list: &'text [Preset],
	) -> Result<Self, SettingError> {
		reject_conflict(table)?;
		if let Some(argv) = value.command.as_deref() {
			return Ok(Self::Command(argv));
		}
		if let Some(argv) = value.format.as_deref() {
			return Ok(Self::Format(argv));
		}
		let name = value.preset.as_deref().unwrap_or(table.name);
		preset_list
			.iter()
			.find(|preset| preset.name == name)
			.map(Self::Preset)
			.ok_or_else(|| missing(table, value, name, preset_list))
	}

	pub(crate) const fn preset(self) -> Option<&'text Preset> {
		match self {
			Self::Preset(preset) => Some(preset),
			Self::Command(_) | Self::Format(_) => None,
		}
	}
}

fn missing(
	table: &CheckTable<'_>,
	value: &CheckValue,
	name: &str,
	preset_list: &[Preset],
) -> SettingError {
	if let Some(entry) = table.entry_map.get("preset").or(table.listed.as_ref()) {
		return unknown_preset(entry, name, preset_list);
	}
	if let Some(entry) = table
		.entry_map
		.values()
		.find(|entry| !CHECK_KEY_LIST.contains(&entry.key))
	{
		return unknown_check_key(entry, name, None, &CHECK_KEY_LIST);
	}
	if value.enable == Some(false) && table.entry_map.len() == 1 {
		return table
			.place
			.error(format!("there is no check '{name}' to disable"));
	}
	let name_list: Vec<&str> = preset_list.iter().map(|preset| preset.name).collect();
	let advice = "add 'command', 'format' or 'preset'";
	table
		.place
		.error(format!(
			"check '{name}' has nothing to run and is not the name of a preset"
		))
		.with_help(suggestion(name, &name_list).map_or_else(
			|| advice.to_owned(),
			|guess| format!("{guess} otherwise {advice}"),
		))
}
