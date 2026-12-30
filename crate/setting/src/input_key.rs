use std::path::Path;

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::entry::Entry;
use crate::input_value::InputValue;
use crate::origin::Origin;
use crate::preset_scope::reads_every_file;
use crate::project_view::ProjectView;
use crate::value_reader::{only_negated, only_negated_error};
use crate::{SettingError, UnitRule};

const EVERY_FILE: &str = "not sure: input = ['**'], every file counts";
const WITHOUT_FILE: &str =
	"not sure: leave 'file' out, then it judges the project and every file counts";

pub(crate) fn verify_input(
	table: &CheckTable<'_>,
	value: &CheckValue,
	origin: &Origin<'_>,
	(project, unit): (&ProjectView<'_>, &UnitRule),
) -> Result<(), SettingError> {
	let own_argv = match *origin {
		Origin::Command(argv) => Some(("command", argv)),
		Origin::Format(argv) => Some(("format", argv)),
		Origin::Preset(_) => None,
	};
	let judges_file = *unit == UnitRule::File;
	match (table.entry_map.get("input"), value.input.as_ref()) {
		(Some(entry), Some(InputValue::Recorded)) => verify_recorded(entry, table, origin, unit),
		(Some(entry), Some(InputValue::Pattern(pattern_list))) => {
			let adds = origin
				.preset()
				.is_some_and(|preset| !judges_file && !reads_every_file(preset.file));
			verify_pattern_list(entry, pattern_list, judges_file, adds)
		}
		_ => match own_argv {
			Some((key, argv)) if judges_file => Err(missing(table, key, argv, project)),
			_ => Ok(()),
		},
	}
}

fn candidate_list(argv: &[String], project: &ProjectView<'_>) -> Vec<String> {
	let Some(program) = argv
		.first()
		.and_then(|program| Path::new(program).file_name()?.to_str())
	else {
		return Vec::new();
	};
	project
		.path_list()
		.iter()
		.filter_map(|path| path.to_str())
		.filter(|path| !path.contains('/'))
		.filter(|path| path.strip_prefix('.').unwrap_or(path).starts_with(program))
		.map(str::to_owned)
		.collect()
}

fn missing(
	table: &CheckTable<'_>,
	key: &str,
	argv: &[String],
	project: &ProjectView<'_>,
) -> SettingError {
	let mut found = candidate_list(argv, project);
	if found.is_empty() {
		found.push(".x.toml".to_owned());
	}
	table
		.entry_map
		.get(key)
		.map_or(table.place, |entry| entry.key_place)
		.error(format!(
			"'{name}' judges file by file, name the other files it reads",
			name = table.name
		))
		.with_help(format!(
			"input = [] when it reads none, or its configuration: input = {list}; {whole}",
			list = toml::Value::from(found),
			whole = if key == "command" {
				WITHOUT_FILE
			} else {
				EVERY_FILE
			}
		))
}

fn verify_pattern_list(
	entry: &Entry<'_>,
	pattern_list: &[String],
	judges_file: bool,
	adds: bool,
) -> Result<(), SettingError> {
	if pattern_list.is_empty() && !judges_file {
		return Err(entry
			.error(format!("key '{key}' must not be empty", key = entry.key))
			.with_help("write '**' for every file"));
	}
	if only_negated(pattern_list) && !adds {
		return Err(only_negated_error(entry));
	}
	Ok(())
}

fn verify_recorded(
	entry: &Entry<'_>,
	table: &CheckTable<'_>,
	origin: &Origin<'_>,
	unit: &UnitRule,
) -> Result<(), SettingError> {
	let name = table.name;
	if let Some(preset) = origin.preset() {
		return Err(entry
			.error(format!(
				"'recorded' is for a 'command' of your own, the preset '{preset}' knows what it reads",
				preset = preset.name
			))
			.with_help("remove 'input', or list the files it reads on top: input = [\"dx/**\"]"));
	}
	if *unit == UnitRule::File {
		return Err(entry
			.error(format!(
				"'recorded' needs a command that judges the whole project, '{name}' judges file by file"
			))
			.with_help("name the other files it reads, input = [] when it reads none"));
	}
	if *unit != UnitRule::Project {
		return Err(entry
			.error(format!(
				"'recorded' needs 1 verdict for the project, 'marker' gives '{name}' 1 per folder"
			))
			.with_help("list the files it reads: input = [\"dx/**\"]"));
	}
	if let Some(network) = table.entry_map.get("network")
		&& network.boolean()?
	{
		return Err(entry
			.error("'recorded' sees which files a run reads, not what it gets from the network")
			.with_help("remove 'network', or list the files it reads: input = [\"dx/**\"]"));
	}
	if let Some(exclude) = table.entry_map.get("exclude") {
		return Err(exclude
			.key_error(
				"'exclude' has no meaning with input = \"recorded\", the run tells what it reads",
			)
			.with_help("remove it, or list the files in 'input'"));
	}
	Ok(())
}
