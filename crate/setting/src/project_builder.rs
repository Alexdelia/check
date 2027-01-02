use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::check_builder::CheckBuilder;
use crate::check_table::CheckTable;
use crate::entry::Entry;
use crate::glob_cache::GlobCache;
use crate::gone_key::gone_key_list;
use crate::graph::{Graph, Node};
use crate::lost_folder::lost_folder;
use crate::merged::Merged;
use crate::path_choice::PathChoice;
use crate::preset::Catalog;
use crate::project_view::ProjectView;
use crate::protected_branch::protect_list;
use crate::repeated_judge::repeated_judge_list;
use crate::shell_table::ShellTable;
use crate::value_reader::only_negated_error;
use crate::{Check, HookSetting, PartialExclude, Project, SettingError, ShellSetting};

const DEFAULT_TIMEOUT: Duration = Duration::from_mins(9);
const DISABLED_WARNING: &str = "no check to run: 'enable = false' turns every check off";
const EMPTY_WARNING: &str = "no check to run: list presets in 'preset' or write a [check.<name>] table, 'check init' proposes some";

pub(crate) fn project(
	merged: &Merged<'_>,
	catalog: Catalog,
	view: ProjectView<'_>,
	source_list: Vec<PathBuf>,
) -> Result<Project, SettingError> {
	let shell = shell(merged, &view)?;
	let cache = GlobCache::default();
	let exclude = Arc::new(exclude(&cache, &merged.exclude_list)?);
	let builder = CheckBuilder {
		cache,
		exclude: Arc::clone(&exclude),
		catalog,
		project: view,
		timeout: timeout(merged)?,
	};
	let mut check_list = Vec::new();
	let mut disabled_list = Vec::new();
	let mut enabled_list = Vec::new();
	let mut error_list = Vec::new();
	let mut idle_list = Vec::new();
	for table in &merged.check_list {
		match builder.check(table) {
			Ok(Some(check)) => {
				idle_list.extend(gone_key_list(table, &check));
				idle_list.extend(lost_folder(
					table,
					&check,
					&merged.exclude_list,
					&builder.project,
				));
				check_list.push(check);
				enabled_list.push(table);
			}
			Ok(None) => disabled_list.push(table.name),
			Err(error) => error_list.push(error),
		}
	}
	if let Some(error) = SettingError::joined(error_list) {
		return Err(error);
	}
	verify_order(&check_list, enabled_list, &disabled_list)?;
	Ok(Project {
		base: merged.base.map(|entry| base(&entry)).transpose()?,
		exclude,
		hook: hook(merged)?,
		shell,
		source_list,
		warning_list: empty_warning(&check_list, &disabled_list)
			.into_iter()
			.chain(repeated_judge_list(&check_list))
			.chain(idle_list)
			.collect(),
		check_list,
		disabled_list: disabled_list.into_iter().map(str::to_owned).collect(),
	})
}

fn base(entry: &Entry<'_>) -> Result<String, SettingError> {
	let name = entry.text()?;
	if name.starts_with('-') || name.contains(char::is_whitespace) {
		return Err(entry.error(format!("'{name}' cannot be the name of a branch")));
	}
	Ok(name)
}

fn empty_warning(check_list: &[Check], disabled_list: &[&str]) -> Option<String> {
	check_list.is_empty().then(|| {
		if disabled_list.is_empty() {
			EMPTY_WARNING.to_owned()
		} else {
			DISABLED_WARNING.to_owned()
		}
	})
}

fn exclude(cache: &GlobCache, entry_list: &[Entry<'_>]) -> Result<PartialExclude, SettingError> {
	let mut choice = PathChoice::default();
	for entry in entry_list {
		choice.extend(PathChoice::read(entry)?);
	}
	let Some(entry) = entry_list.first() else {
		return Ok(PartialExclude::default());
	};
	if choice.takes_nothing() {
		return Err(only_negated_error(entry));
	}
	PartialExclude::build(cache, &choice).map_err(|cause| entry.error(cause))
}

fn hook(merged: &Merged<'_>) -> Result<HookSetting, SettingError> {
	let default = HookSetting::default();
	Ok(HookSetting {
		fix: merged
			.hook_map
			.get("fix")
			.map_or(Ok(default.fix), Entry::boolean)?,
		protect_list: merged
			.hook_map
			.get("protect")
			.map_or(Ok(default.protect_list), protect_list)?,
	})
}

fn shell(merged: &Merged<'_>, view: &ProjectView<'_>) -> Result<ShellSetting, SettingError> {
	ShellTable {
		entry_map: &merged.shell_map,
		view,
	}
	.setting()
}

fn timeout(merged: &Merged<'_>) -> Result<Duration, SettingError> {
	merged
		.timeout
		.map_or(Ok(DEFAULT_TIMEOUT), |entry| entry.duration())
}

fn verify_order(
	check_list: &[Check],
	enabled_list: Vec<&CheckTable<'_>>,
	disabled_list: &[&str],
) -> Result<(), SettingError> {
	let node_list = check_list
		.iter()
		.zip(enabled_list)
		.map(|(check, table)| Node {
			after_list: &check.after_list,
			table,
		});
	Graph::new(node_list, disabled_list).verify()
}
