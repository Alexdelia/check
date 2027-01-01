use std::iter;

use finding::Parser;

use crate::batch_key::takes_batch;
use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::placeholder::{PlaceholderRule, runs_per_file};
use crate::{
	FILE_PLACEHOLDER, FileArgument, Kind, SettingError, ToolCommand, ToolFormat, UnitRule,
	VARIANT_PLACEHOLDER,
};

const NEEDS_FILE: &str = "needs the key 'file'";
const NEEDS_VARIANT: &str = "needs the key 'variant'";
const NOT_IN_FORMAT: &str = "cannot be used in 'format'";
const NOT_PER_DIRECTORY: &str = "cannot be used here, the check runs once per directory";
const NOT_PER_PROJECT: &str = "cannot be used here, the check gives 1 verdict for the project";
const NOT_HERE: &str = "cannot be used here, its place is decided by the preset or the command";
const OPTION_END: &str = "--";
const PASSED_EXIT: i32 = 0;
const RAW_PARSER: &str = "raw";
const WARNING_KEY: &str = "warning_fails";

pub(crate) fn own_command(argv: &[String]) -> Kind {
	let file_argument = if argv
		.iter()
		.any(|argument| argument.contains(FILE_PLACEHOLDER))
	{
		FileArgument::Placeholder
	} else {
		FileArgument::Append
	};
	Kind::Command(ToolCommand {
		argv: argv.to_vec(),
		file_argument,
		..ToolCommand::default()
	})
}

pub(crate) fn own_format(argv: &[String]) -> Kind {
	Kind::Format(ToolFormat {
		argv: argv.to_vec(),
		..ToolFormat::default()
	})
}

pub(crate) fn tuned(
	kind: Kind,
	table: &CheckTable<'_>,
	value: &CheckValue,
	unit: &UnitRule,
) -> Result<Kind, SettingError> {
	verify_placeholder(table, value, unit)?;
	match kind {
		Kind::Command(command) => tuned_command(command, table, value, unit).map(Kind::Command),
		Kind::Format(format) => tuned_format(format, table, value).map(Kind::Format),
		Kind::Policy(_) => Ok(kind),
		Kind::Test(mut rule) => {
			add_program(&mut rule.program_list, value);
			Ok(Kind::Test(rule))
		}
	}
}

fn add_program(program_list: &mut Vec<String>, value: &CheckValue) {
	for program in value.program.iter().flatten() {
		if !program_list.contains(program) {
			program_list.push(program.clone());
		}
	}
}

fn argv_iter(command: &mut ToolCommand) -> impl Iterator<Item = &mut Vec<String>> {
	iter::once(&mut command.argv).chain(
		command
			.argv_group_list
			.iter_mut()
			.map(|group| &mut group.argv),
	)
}

fn file_argument(command: &ToolCommand, unit: &UnitRule) -> FileArgument {
	if *unit == UnitRule::File {
		command.file_argument
	} else {
		FileArgument::Unused
	}
}

fn file_refusal(value: &CheckValue, unit: &UnitRule) -> Option<&'static str> {
	if *unit == UnitRule::File {
		None
	} else if value.marker.is_some() {
		Some(NOT_PER_DIRECTORY)
	} else if value.command.is_some() {
		Some(NEEDS_FILE)
	} else {
		Some(NOT_PER_PROJECT)
	}
}

fn judged(mut command: ToolCommand, value: &CheckValue) -> ToolCommand {
	if let Some(exit_list) = value.pass_exit.as_ref() {
		command.pass_exit_list.clone_from(exit_list);
	}
	if command.pass_exit_list.is_empty() {
		command.pass_exit_list.push(PASSED_EXIT);
	}
	if let Some(exit_list) = value.finding_exit.as_ref() {
		command.finding_exit_list.clone_from(exit_list);
	} else {
		let pass_exit_list = &command.pass_exit_list;
		command
			.finding_exit_list
			.retain(|code| !pass_exit_list.contains(code));
	}
	if let Some(parser) = value.parser.as_ref() {
		command.parser = parser.clone();
	}
	command.warning_fails = value.warning_fails.unwrap_or(command.warning_fails);
	command
}

fn place_variant(argv: &mut Vec<String>) {
	if argv.iter().any(|argument| argument == VARIANT_PLACEHOLDER) {
		return;
	}
	let end = argv
		.iter()
		.position(|argument| argument.contains(FILE_PLACEHOLDER))
		.unwrap_or(argv.len());
	let before = end.saturating_sub(1);
	let at = if argv
		.get(before)
		.is_some_and(|argument| argument == OPTION_END)
	{
		before
	} else {
		end
	};
	argv.insert(at.max(1), VARIANT_PLACEHOLDER.to_owned());
}

fn splits(command: &ToolCommand) -> bool {
	runs_per_file(&command.argv) || command.fix.as_deref().is_some_and(runs_per_file)
}

fn tuned_command(
	built: ToolCommand,
	table: &CheckTable<'_>,
	value: &CheckValue,
	unit: &UnitRule,
) -> Result<ToolCommand, SettingError> {
	let mut command = judged(built, value);
	verify_exit(table, &command)?;
	verify_warning(table, value, &command)?;
	if value.fix.is_some() {
		command.fix.clone_from(&value.fix);
		for group in &mut command.argv_group_list {
			group.fix.clone_from(&value.fix);
		}
	}
	add_program(&mut command.program_list, value);
	if let Some(variant_list) = value.variant.as_ref() {
		command.variant_list.clone_from(variant_list);
	}
	if command.variant_list.is_empty() {
		for argv in argv_iter(&mut command) {
			argv.retain(|argument| argument != VARIANT_PLACEHOLDER);
		}
	} else {
		argv_iter(&mut command).for_each(place_variant);
	}
	command.file_argument = file_argument(&command, unit);
	let batch = takes_batch(table, value, unit)?;
	if command.file_argument != FileArgument::Unused && (!batch || splits(&command)) {
		command.file_limit = Some(1);
	}
	Ok(command)
}

fn tuned_format(
	mut format: ToolFormat,
	table: &CheckTable<'_>,
	value: &CheckValue,
) -> Result<ToolFormat, SettingError> {
	add_program(&mut format.program_list, value);
	match (value.format.as_ref(), table.entry_map.get("format")) {
		(Some(argv), Some(entry)) if runs_per_file(argv) => Err(entry.error(format!(
			"'{FILE_PLACEHOLDER}' must be an argument of its own, after the program"
		))),
		_ => Ok(format),
	}
}

fn verify_exit(table: &CheckTable<'_>, command: &ToolCommand) -> Result<(), SettingError> {
	let Some(code) = command
		.finding_exit_list
		.iter()
		.find(|code| command.pass_exit_list.contains(code))
	else {
		return Ok(());
	};
	Err(table
		.place_of("finding_exit")
		.error(format!(
			"exit code {code} means both passed and found something"
		))
		.with_help("take it out of 'finding_exit' or give 'pass_exit' without it"))
}

fn verify_placeholder(
	table: &CheckTable<'_>,
	value: &CheckValue,
	unit: &UnitRule,
) -> Result<(), SettingError> {
	let command = PlaceholderRule {
		file: file_refusal(value, unit),
		variant: value.variant.is_none().then_some(NEEDS_VARIANT),
	};
	let format = PlaceholderRule {
		file: None,
		variant: Some(NOT_IN_FORMAT),
	};
	let argument = PlaceholderRule {
		file: Some(NOT_HERE),
		variant: Some(NOT_HERE),
	};
	command.verify(table, "command")?;
	command.verify(table, "fix")?;
	format.verify(table, "format")?;
	argument.verify(table, "argument")?;
	argument.verify(table, "variant")
}

fn verify_warning(
	table: &CheckTable<'_>,
	value: &CheckValue,
	command: &ToolCommand,
) -> Result<(), SettingError> {
	if value.warning_fails != Some(true) || !matches!(command.parser, Parser::Guess | Parser::Raw) {
		return Ok(());
	}
	let name_list: Vec<&str> = Parser::name_list()
		.iter()
		.copied()
		.filter(|&name| name != RAW_PARSER)
		.collect();
	Err(table
		.entry_map
		.get(WARNING_KEY)
		.map_or(table.place, |entry| entry.key_place)
		.error(format!(
			"'{WARNING_KEY}' needs a 'parser' that reads warnings, '{RAW_PARSER}' reads none"
		))
		.with_help(format!(
			"parsers: {list}, or {{ pattern = \"..\" }}",
			list = name_list.join(", ")
		)))
}
