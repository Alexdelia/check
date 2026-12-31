use std::path::Path;

use setting::PathRegex;

use super::file_tag::{script_list, tag_glob_list};
use super::known_hook::KnownHook;
use super::repository_view::RepositoryView;
use super::source_file::SourceFile;
use super::source_hook::SourceHook;
use super::tool_use::ToolOrigin;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HookFile {
	pub condition_list: Vec<String>,
	pub exclude_list: Vec<String>,
	pub exclude_regex_list: Vec<String>,
	pub file_list: Vec<String>,
	pub origin: ToolOrigin,
	pub script_list: Vec<String>,
}

impl HookFile {
	pub(super) fn of(
		hook: &SourceHook,
		source: &SourceFile,
		view: &RepositoryView,
	) -> Result<Self, String> {
		let either_list = either_list(hook);
		let exclude_list = tagged(&[], &hook.excluded_type_list, view)?;
		let file_list = tagged(&hook.type_list, &either_list, view)?;
		let tag_list = [hook.type_list.as_slice(), &either_list].concat();
		let condition_list = [&source.file, &hook.file].into_iter().flatten();
		let taken_list = [&source.exclude, &hook.exclude].into_iter().flatten();
		let is_judged = |path: &String| {
			condition_list.clone().all(|regex| finds(regex, path))
				&& !taken_list.clone().any(|regex| finds(regex, path))
		};
		let mut script_list = script_list(&tag_list, &exclude_list, view);
		script_list.retain(is_judged);
		Ok(Self {
			condition_list: condition_list.cloned().collect(),
			exclude_list,
			exclude_regex_list: hook.exclude.iter().cloned().collect(),
			file_list,
			origin: origin(hook),
			script_list,
		})
	}
}

fn either_list(hook: &SourceHook) -> Vec<String> {
	let is_plain = hook.type_list.is_empty() && hook.type_or_list.is_empty();
	KnownHook::find(&hook.id).filter(|_| is_plain).map_or_else(
		|| hook.type_or_list.clone(),
		|known| known.type_list.iter().map(|&tag| tag.to_owned()).collect(),
	)
}

fn finds(regex: &str, path: &str) -> bool {
	PathRegex::read(regex).is_ok_and(|found| found.finds(Path::new(path)) == Some(true))
}

fn tagged(
	every_list: &[String],
	either_list: &[String],
	view: &RepositoryView,
) -> Result<Vec<String>, String> {
	tag_glob_list(every_list, either_list, view)
		.map_err(|tag| format!("its file type {name} has no pattern", name = tag.0))
}

fn origin(hook: &SourceHook) -> ToolOrigin {
	let names_type = !(hook.type_list.is_empty() && hook.type_or_list.is_empty());
	if names_type || hook.is_local || KnownHook::find(&hook.id).is_none() {
		ToolOrigin::Hook
	} else {
		ToolOrigin::KnownHook
	}
}
