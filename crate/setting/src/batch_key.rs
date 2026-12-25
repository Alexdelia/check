use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::placeholder::embedded_file;
use crate::{SettingError, UnitRule};

pub(crate) fn takes_batch(
	table: &CheckTable<'_>,
	value: &CheckValue,
	unit: &UnitRule,
) -> Result<bool, SettingError> {
	let Some(entry) = table.entry_map.get("batch") else {
		return Ok(value.command.is_none());
	};
	if *unit != UnitRule::File {
		return Err(entry
			.key_error(format!(
				"key 'batch' has no meaning on '{name}', which is not given files",
				name = table.name
			))
			.with_help("remove it, or say which files the command judges with 'file'"));
	}
	let batch = value.batch == Some(true);
	let embedded = [value.command.as_deref(), value.fix.as_deref()]
		.into_iter()
		.flatten()
		.find_map(embedded_file);
	match embedded {
		Some(argument) if batch => Err(entry
			.error(format!(
				"'batch' gives many files to 1 process, '{argument}' takes 1"
			))
			.with_help(
				"write '{file}' as an argument of its own, after the program, or remove 'batch'",
			)),
		_ => Ok(batch),
	}
}
