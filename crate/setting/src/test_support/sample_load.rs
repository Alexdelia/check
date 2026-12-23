use std::io;
use std::path::Path;

use crate::load::load_with;
use crate::test_support::sample_preset::SAMPLE_PRESET_LIST;
use crate::{Check, FILE_NAME, Kind, Project, SettingError, ToolCommand};

pub(crate) fn command_of(check: Check) -> ToolCommand {
	let Kind::Command(command) = check.kind else {
		panic!("check '{name}' is no command", name = check.name);
	};
	command
}

pub(crate) fn failure(text: &str) -> String {
	failure_of(&[(FILE_NAME, text)])
}

pub(crate) fn failure_of(file_list: &[(&str, &str)]) -> String {
	let error = load_list(file_list).unwrap_err();
	error.help.as_ref().map_or_else(
		|| error.to_string(),
		|help| format!("{error}\n  help: {help}"),
	)
}

pub(crate) fn load_list(file_list: &[(&str, &str)]) -> Result<Project, SettingError> {
	load_with(
		Path::new(FILE_NAME),
		&|path| read(file_list, path),
		SAMPLE_PRESET_LIST,
	)
}

pub(crate) fn only_check(text: &str) -> Check {
	let mut check_list = project(text).check_list;
	assert_eq!(check_list.len(), 1);
	check_list.remove(0)
}

pub(crate) fn project(text: &str) -> Project {
	load_list(&[(FILE_NAME, text)]).unwrap()
}

fn read(file_list: &[(&str, &str)], path: &Path) -> io::Result<Option<String>> {
	if path == Path::new("broken.toml") {
		return Err(io::Error::from(io::ErrorKind::PermissionDenied));
	}
	if path == Path::new("binary.conf") {
		return Err(io::Error::from(io::ErrorKind::InvalidData));
	}
	if path == Path::new("dx/lint.toml") {
		return Ok(Some(String::new()));
	}
	Ok(file_list
		.iter()
		.find(|&&(name, _)| Path::new(name) == path)
		.map(|&(_, text)| text.to_owned()))
}
