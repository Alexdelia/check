use std::iter::once;
use std::path::{Path, PathBuf};

use setting::{closest, preset_list};
use ui::prose;
use ui::resource::{hinted_command, path, value};
use workspace::{FoundSetting, SettingFile};

use crate::failure::Failure;
use crate::misplaced_word::command_name_list;
use crate::process_host::ProcessHost;

const CONFIG_OPTION: &str = "--config";
const LIST_COMMAND: [&str; 2] = ["check", "list"];

#[derive(Clone, Debug)]
pub(crate) struct KnownName {
	pub check_list: Vec<String>,
	pub directory: PathBuf,
	pub disabled_list: Vec<String>,
	pub file: SettingFile,
	pub typed: Option<PathBuf>,
}

impl KnownName {
	fn is_skippable(&self, name: &String) -> bool {
		self.check_list.contains(name) || self.disabled_list.contains(name)
	}

	pub(crate) fn new(host: &ProcessHost, typed: Option<&Path>, found: FoundSetting) -> Self {
		Self {
			check_list: found
				.project
				.check_list
				.into_iter()
				.map(|check| check.name)
				.collect(),
			directory: host.caller.directory.clone(),
			disabled_list: found.project.disabled_list,
			file: found.file,
			typed: typed.map(Path::to_path_buf),
		}
	}

	fn suggested(&self, name: &str, candidate_list: &[String]) -> Failure {
		if preset_list().iter().any(|preset| preset.name == name) {
			return missing(name).with_help(prose!(
				"a preset has this name: add it to {} in {}",
				value("preset"),
				path::file(&self.file.path)
			));
		}
		let known: Vec<&str> = candidate_list.iter().map(String::as_str).collect();
		let found = closest(name, &known).join(" or ");
		let typed = self.typed.as_ref().map(|given| given.display().to_string());
		let argv: Vec<&str> = LIST_COMMAND
			.into_iter()
			.chain(typed.iter().flat_map(|given| [CONFIG_OPTION, given]))
			.collect();
		let list = hinted_command(&argv);
		missing(name).with_help(if found.is_empty() {
			prose!("every name: {}", list)
		} else {
			prose!("did you mean {}? every name: {}", value(&found), list)
		})
	}

	fn turned_off(&self, name: &str) -> Failure {
		Failure::usage(format!("'{name}' is turned off")).with_help(prose!(
			"set {} for {} in {}",
			value("enable = true"),
			value(&format!("[check.{name}]")),
			path::file(&self.file.path)
		))
	}
}

pub(crate) fn unknown_name(name_list: &[String], known: &KnownName) -> Option<Failure> {
	let unknown_list: Vec<&str> = name_list
		.iter()
		.filter(|name| !known.check_list.contains(name))
		.map(String::as_str)
		.collect();
	let first = *unknown_list.first()?;
	if known.disabled_list.iter().any(|name| name == first) {
		return Some(known.turned_off(first));
	}
	let path_list: Vec<&str> = unknown_list
		.iter()
		.copied()
		.filter(|name| is_path(&known.directory, name))
		.collect();
	if path_list.contains(&first) {
		let argv: Vec<&str> = once("check")
			.chain(path_list.into_iter().flat_map(|given| ["--file", given]))
			.collect();
		return Some(missing(first).with_command(&argv));
	}
	let candidate_list = [known.check_list.as_slice(), &command_name_list()].concat();
	Some(known.suggested(first, &candidate_list))
}

pub(crate) fn unknown_skip(
	skip_list: &[String],
	variable_list: &[String],
	known: &KnownName,
) -> Option<Failure> {
	let check_list = known.check_list.as_slice();
	let unknown = |name: &&String| !known.is_skippable(name);
	if let Some(name) = skip_list.iter().find(unknown) {
		return Some(known.suggested(name, check_list));
	}
	variable_list.iter().find(unknown).map(|name| {
		let failure = known.suggested(name, check_list);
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
