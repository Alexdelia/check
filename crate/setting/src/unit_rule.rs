use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::entry::Entry;
use crate::folder_choice::marked_by;
use crate::input_line::InputLine;
use crate::message_key::judges_message;
use crate::origin::Origin;
use crate::preset_scope::reads_every_file;
use crate::{DirectoryRule, Preset, SettingError, UnitFolder, UnitRule};

pub(crate) fn unit_rule(
	table: &CheckTable<'_>,
	value: &CheckValue,
	origin: &Origin<'_>,
) -> Result<UnitRule, SettingError> {
	let base = match *origin {
		Origin::Command(_) if judges_message(value, origin) => UnitRule::File,
		Origin::Command(_) if value.file.is_none() => UnitRule::Project,
		Origin::Command(_) | Origin::Format(_) => UnitRule::File,
		Origin::Preset(preset) => preset.unit_rule(),
	};
	if base == UnitRule::Project {
		verify_project(table, value, origin.preset())?;
	}
	let (Some(entry), Some(marker)) = (table.entry_map.get("marker"), value.marker.as_ref()) else {
		let is_fixed = value.directory.is_some() && matches!(base, UnitRule::Directory(_));
		return Ok(if is_fixed {
			UnitRule::Directory(UnitFolder {
				marker_list: Vec::new(),
				rule: DirectoryRule::Root,
			})
		} else {
			base
		});
	};
	verify_marker(entry, table.name, value, &base)?;
	Ok(UnitRule::Directory(UnitFolder {
		marker_list: marked_by(marker),
		rule: DirectoryRule::Nearest,
	}))
}

fn verify_marker(
	entry: &Entry<'_>,
	name: &str,
	value: &CheckValue,
	base: &UnitRule,
) -> Result<(), SettingError> {
	if *base == UnitRule::File {
		return Err(entry
			.key_error(format!(
				"key 'marker' has no meaning on '{name}', which gives 1 verdict per file"
			))
			.with_help("a command with 'marker' takes 'input', not 'file'"));
	}
	if value.directory.is_some() {
		return Err(entry
			.key_error("'marker' and 'directory' both say where the command runs")
			.with_help("keep 1 of them"));
	}
	Ok(())
}

fn verify_project(
	table: &CheckTable<'_>,
	value: &CheckValue,
	preset: Option<&Preset>,
) -> Result<(), SettingError> {
	let name = table.name;
	let reads_part = preset.is_some_and(|found| !reads_every_file(found.file));
	let has_marker = value.marker.is_some();
	if let Some(entry) = table.entry_map.get("file") {
		let (unit, help) = if has_marker {
			(
				"per folder",
				"take folders away with 'exclude', add files it reads with 'input'",
			)
		} else if reads_part {
			(
				"for the project",
				"add files it reads with 'input', '!pattern' there takes files away",
			)
		} else {
			("for the project", "say which files it reads with 'input'")
		};
		return Err(entry
			.key_error(format!(
				"key 'file' has no meaning on '{name}', which gives 1 verdict {unit}"
			))
			.with_help(help));
	}
	if let Some(entry) = table.entry_map.get("exclude")
		&& preset.is_some()
		&& !has_marker
	{
		let default_list: &[&str] = if reads_part { &[] } else { &["**"] };
		let exclude = value.exclude.clone().unwrap_or_default();
		let line = InputLine::instead_of(&exclude, table, default_list);
		return Err(entry
			.key_error(format!(
				"'exclude' has no meaning on '{name}', it judges the whole project"
			))
			.with_help(format!(
				"leave files out of its input: {text}{cause}",
				cause = line.cause,
				text = line.text
			)));
	}
	Ok(())
}
