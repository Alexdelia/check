use std::iter::once;
use std::path::Path;

use setting::{closest, preset_list};
use ui::prose;
use ui::resource::{hinted_command, value};

use crate::failure::Failure;
use crate::misplaced_word::command_name_list;

const LIST_COMMAND: [&str; 2] = ["check", "list"];

pub(crate) fn unknown_name(
	name_list: &[String],
	check_list: &[String],
	directory: &Path,
) -> Option<Failure> {
	let unknown_list: Vec<&str> = name_list
		.iter()
		.filter(|name| !check_list.contains(name))
		.map(String::as_str)
		.collect();
	let first = *unknown_list.first()?;
	let path_list: Vec<&str> = unknown_list
		.iter()
		.copied()
		.filter(|name| is_path(directory, name))
		.collect();
	if path_list.contains(&first) {
		let argv: Vec<&str> = once("check")
			.chain(path_list.into_iter().flat_map(|path| ["--file", path]))
			.collect();
		return Some(missing(first).with_command(&argv));
	}
	let candidate_list = [check_list, &command_name_list()].concat();
	Some(suggested(first, &candidate_list))
}

pub(crate) fn unknown_skip(
	skip_list: &[String],
	variable_list: &[String],
	check_list: &[String],
) -> Option<Failure> {
	let unknown = |name: &&String| !check_list.contains(name);
	if let Some(name) = skip_list.iter().find(unknown) {
		return Some(suggested(name, check_list));
	}
	variable_list.iter().find(unknown).map(|name| {
		let failure = suggested(name, check_list);
		Failure {
			message: format!("{message}, given by CHECK_SKIP", message = failure.message),
			..failure
		}
	})
}

fn is_path(directory: &Path, name: &str) -> bool {
	name.contains('/') || directory.join(name).symlink_metadata().is_ok()
}

fn missing(name: &str) -> Failure {
	Failure::usage(format!("no check is named '{name}'"))
}

fn suggested(name: &str, candidate_list: &[String]) -> Failure {
	if preset_list().iter().any(|preset| preset.name == name) {
		return missing(name).with_help(prose!(
			"a preset has this name: add it to {} in check.toml",
			value("preset")
		));
	}
	let known: Vec<&str> = candidate_list.iter().map(String::as_str).collect();
	let found = closest(name, &known).join(" or ");
	let list = hinted_command(&LIST_COMMAND);
	missing(name).with_help(if found.is_empty() {
		prose!("every name: {}", list)
	} else {
		prose!("did you mean {}? every name: {}", value(&found), list)
	})
}
