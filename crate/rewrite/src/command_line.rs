use std::ffi::OsString;
use std::path::Path;

use setting::{ArgvGroup, FILE_PLACEHOLDER, ROOT_PLACEHOLDER, ToolFormat};

use crate::file_name::{FileName, is_embedded, rendered};
use crate::relative_path::clean;

const PLAIN_MARK_LIST: &str = "%+,-./:=@_";

pub(crate) fn argument_list(
	template: &[String],
	root: &Path,
	name_list: &[FileName],
) -> Vec<OsString> {
	template
		.iter()
		.flat_map(|argument| {
			if argument == FILE_PLACEHOLDER {
				name_list.iter().map(FileName::argument).collect()
			} else {
				vec![rendered(argument, root, name_list.first())]
			}
		})
		.collect()
}

pub(crate) fn asking_template(format: &ToolFormat, path: &Path) -> Option<Vec<String>> {
	let argv = group_of(format, path).map_or(&format.ask_argv, |group| &group.ask_argv);
	argv.as_deref().map(with_file)
}

pub(crate) fn command_text(template: &[String], root: &Path) -> String {
	let line = template
		.iter()
		.map(|argument| quoted(&argument.replace(ROOT_PLACEHOLDER, &root.to_string_lossy())))
		.collect::<Vec<_>>()
		.join(" ");
	format!("$ {line}")
}

pub(crate) fn program(template: &[String]) -> &str {
	template.first().map_or("", String::as_str)
}

fn quoted(argument: &str) -> String {
	let is_plain = !argument.is_empty()
		&& argument
			.replace(FILE_PLACEHOLDER, "_")
			.chars()
			.all(|character| {
				character.is_ascii_alphanumeric() || PLAIN_MARK_LIST.contains(character)
			});
	if is_plain {
		argument.to_owned()
	} else {
		format!("'{text}'", text = argument.replace('\'', r"'\''"))
	}
}

pub(crate) fn takes_one_file(template: &[String]) -> bool {
	template.iter().any(|argument| is_embedded(argument))
}

fn group_of<'format>(format: &'format ToolFormat, path: &Path) -> Option<&'format ArgvGroup> {
	format
		.argv_group_list
		.iter()
		.map(|group| (clean(&group.directory), group))
		.filter(|(directory, _)| path.starts_with(directory))
		.max_by_key(|(directory, _)| directory.components().count())
		.map(|(_, group)| group)
}

pub(crate) fn template_of<'format>(format: &'format ToolFormat, path: &Path) -> &'format [String] {
	group_of(format, path).map_or(&format.argv, |group| &group.argv)
}

pub(crate) fn with_file(template: &[String]) -> Vec<String> {
	let mut complete = template.to_vec();
	if !template
		.iter()
		.any(|argument| argument.contains(FILE_PLACEHOLDER))
	{
		complete.push(FILE_PLACEHOLDER.to_owned());
	}
	complete
}
