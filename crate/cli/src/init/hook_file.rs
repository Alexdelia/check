use std::path::{Path, PathBuf};
use std::slice;

use setting::{FileRule, PathRegex};

use super::file_tag::{script_list, tag_glob_list};
use super::hook_pattern::{exclusion, narrowing};
use super::hook_type::HookType;
use super::repository_view::RepositoryView;
use super::source_file::SourceFile;
use super::source_hook::SourceHook;
use super::tool_use::ToolOrigin;

const EVERY_FILE: &str = "**";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HookFile {
	pub condition_list: Vec<String>,
	pub exclude_list: Vec<String>,
	pub exclude_regex_list: Vec<String>,
	pub file_list: Vec<String>,
	pub given_list: Vec<PathBuf>,
	pub later_list: Vec<PathBuf>,
	pub origin: ToolOrigin,
	pub script_list: Vec<PathBuf>,
}

struct PathChoice<'hook> {
	condition_list: Vec<&'hook PathRegex>,
	taken_list: Vec<&'hook PathRegex>,
}

impl HookFile {
	pub(super) fn of(
		hook: &SourceHook,
		source: &SourceFile,
		view: &RepositoryView,
	) -> Result<Self, String> {
		let hook_type = HookType::of(hook);
		let exclude_list = tagged(
			&[],
			hook.excluded_type_list.as_deref().unwrap_or_default(),
			view,
		)?;
		let unwanted_list = unwanted_list(&hook_type, view);
		let mut file_list = tagged(&hook_type.every_list, &hook_type.either_list, view)?;
		file_list.retain(|glob| !unwanted_list.contains(glob));
		let given = PathChoice::of(hook, source);
		let left_out_list = [exclude_list.as_slice(), &unwanted_list].concat();
		let tag_list = [hook_type.every_list.as_slice(), &hook_type.either_list].concat();
		let mut script_list = script_list(&tag_list, &left_out_list, view);
		script_list.retain(|path| given.takes(path));
		let is_of_unknown_type = hook_type.origin == ToolOrigin::KnownHook && tag_list.is_empty();
		let named_list = if file_list.is_empty() && !is_of_unknown_type {
			vec![EVERY_FILE.to_owned()]
		} else {
			file_list.clone()
		};
		Ok(Self {
			condition_list: [&source.file, &hook.file]
				.into_iter()
				.filter_map(|regex| narrowing(regex.as_ref()))
				.map(|regex| regex.text().to_owned())
				.collect(),
			exclude_list,
			exclude_regex_list: given
				.taken_list
				.iter()
				.map(|regex| regex.text().to_owned())
				.collect(),
			given_list: given_list(&named_list, &left_out_list, &given, view)?,
			later_list: given_list(&hook_type.later_name_list, &left_out_list, &given, view)?,
			file_list,
			origin: hook_type.origin,
			script_list,
		})
	}
}

impl<'hook> PathChoice<'hook> {
	fn of(hook: &'hook SourceHook, source: &'hook SourceFile) -> Self {
		let condition_list = [source.file.as_ref(), hook.file.as_ref()];
		let taken_list = [source.exclude.as_ref(), hook.exclude.as_ref()];
		Self {
			condition_list: condition_list.into_iter().filter_map(narrowing).collect(),
			taken_list: taken_list.into_iter().filter_map(exclusion).collect(),
		}
	}

	fn takes(&self, path: &Path) -> bool {
		self.condition_list
			.iter()
			.all(|regex| regex.finds(path) != Some(false))
			&& !self
				.taken_list
				.iter()
				.any(|regex| regex.finds(path) == Some(true))
	}
}

fn given_list(
	named_list: &[String],
	left_out_list: &[String],
	given: &PathChoice<'_>,
	view: &RepositoryView,
) -> Result<Vec<PathBuf>, String> {
	let named = FileRule::new(named_list, left_out_list)?;
	Ok(view
		.path_list
		.iter()
		.filter(|path| named.selects(path) && given.takes(path))
		.cloned()
		.collect())
}

fn tagged(
	every_list: &[String],
	either_list: &[String],
	view: &RepositoryView,
) -> Result<Vec<String>, String> {
	tag_glob_list(every_list, either_list, view)
		.map_err(|tag| format!("its file type {name} has no pattern", name = tag.0))
}

fn unwanted_list(hook_type: &HookType, view: &RepositoryView) -> Vec<String> {
	hook_type
		.excluded_list
		.iter()
		.filter_map(|tag| tag_glob_list(&[], slice::from_ref(tag), view).ok())
		.flatten()
		.collect()
}
