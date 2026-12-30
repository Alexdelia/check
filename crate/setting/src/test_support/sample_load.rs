use std::io;
use std::path::{Path, PathBuf};

use crate::load::load_with;
use crate::project_view::ProjectView;
use crate::running_version::RUNNING_VERSION;
use crate::test_support::sample_preset::SAMPLE_PRESET_LIST;
use crate::{
	Check, FILE_NAME, Kind, Listing, Preset, Project, SettingError, ToolCommand, preset_list,
};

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
	shown(&load_list(file_list).unwrap_err())
}

pub(crate) fn load_list(file_list: &[(&str, &str)]) -> Result<Project, SettingError> {
	load_with(
		Path::new(FILE_NAME),
		ProjectView::new(&|path| read(file_list, path), None),
		SAMPLE_PRESET_LIST,
	)
}

pub(crate) fn load_repository(file_list: &[(&str, &str)]) -> Result<Project, SettingError> {
	load_repository_with(file_list, preset_list())
}

pub(crate) fn load_repository_from(
	file: &str,
	file_list: &[(&str, &str)],
	preset_list: &[Preset],
	own_path: &dyn Fn(&Path) -> Option<PathBuf>,
) -> Result<Project, SettingError> {
	let content = |path: &Path| read(file_list, path).ok().flatten().map(String::into_bytes);
	let path_list: Vec<&Path> = file_list.iter().map(|&(name, _)| Path::new(name)).collect();
	let listing = Listing {
		path_list: &path_list,
		read_list: &|wanted| wanted.iter().map(|path| content(path)).collect(),
	};
	load_with(
		Path::new(file),
		ProjectView::new(&|path| read(file_list, path), Some(listing)).with_own_path(own_path),
		preset_list,
	)
}

pub(crate) fn load_repository_with(
	file_list: &[(&str, &str)],
	preset_list: &[Preset],
) -> Result<Project, SettingError> {
	load_repository_from(FILE_NAME, file_list, preset_list, &|_| None)
}

pub(crate) fn only_check(text: &str) -> Check {
	let mut check_list = project(text).check_list;
	assert_eq!(check_list.len(), 1);
	check_list.remove(0)
}

pub(crate) fn project(text: &str) -> Project {
	load_list(&[(FILE_NAME, text)]).unwrap()
}

pub(crate) fn shown(error: &SettingError) -> String {
	error
		.help
		.as_ref()
		.map_or_else(
			|| error.to_string(),
			|help| format!("{error}\n  help: {help}"),
		)
		.replace(RUNNING_VERSION, "<version>")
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
