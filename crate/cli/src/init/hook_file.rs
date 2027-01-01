use std::collections::BTreeSet;
use std::path::Path;

use setting::FileRule;

use super::file_pattern::glob_list;
use super::file_tag::{script_list, tag_glob_list};
use super::known_hook::KnownHook;
use super::repository_view::RepositoryView;
use super::source_file::SourceFile;
use super::source_hook::SourceHook;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HookFile {
	pub exclude_list: Vec<String>,
	pub file_list: Vec<String>,
	pub is_by_type: bool,
	pub script_list: Vec<String>,
}

impl HookFile {
	pub(super) fn of(
		hook: &SourceHook,
		source: &SourceFile,
		view: &RepositoryView,
	) -> Result<Self, String> {
		let either_list = either_list(hook);
		let exclude_list = exclude_list(hook, source, view)?;
		let file_list = file_list(hook, &either_list, view)?;
		let tag_list = [hook.type_list.as_slice(), &either_list].concat();
		let mut script_list = script_list(&tag_list, &exclude_list, view);
		if let Some(pattern) = &hook.file {
			let named = FileRule::new(&globs(pattern)?, &[])?;
			script_list.retain(|path| named.selects(Path::new(path)));
		}
		Ok(Self {
			exclude_list,
			file_list,
			is_by_type: hook.file.is_none(),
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

fn exclude_list(
	hook: &SourceHook,
	source: &SourceFile,
	view: &RepositoryView,
) -> Result<Vec<String>, String> {
	let mut found: Vec<String> = Vec::new();
	for pattern in [&source.exclude, &hook.exclude].into_iter().flatten() {
		found.extend(globs(pattern)?);
	}
	found.extend(tagged(&[], &hook.excluded_type_list, view)?);
	let mut seen_set = BTreeSet::new();
	found.retain(|glob| seen_set.insert(glob.clone()));
	Ok(found)
}

fn file_list(
	hook: &SourceHook,
	either_list: &[String],
	view: &RepositoryView,
) -> Result<Vec<String>, String> {
	let tagged = tagged(&hook.type_list, either_list, view)?;
	let Some(pattern) = &hook.file else {
		return Ok(tagged);
	};
	let named = globs(pattern)?;
	let is_inside = |glob: &String| {
		tagged
			.iter()
			.any(|tag| glob.ends_with(tag.trim_start_matches('*')))
	};
	if tagged.is_empty() || named.iter().all(is_inside) {
		return Ok(named);
	}
	named
		.iter()
		.map(|glob| glob.strip_suffix("/**"))
		.collect::<Option<Vec<_>>>()
		.map(|folder_list| {
			folder_list
				.iter()
				.flat_map(|folder| tagged.iter().map(move |tag| format!("{folder}/**/{tag}")))
				.collect()
		})
		.ok_or_else(|| format!("its pattern {pattern} and its file type do not fit in 1 list"))
}

fn globs(pattern: &str) -> Result<Vec<String>, String> {
	glob_list(pattern)
		.ok_or_else(|| format!("its pattern {pattern} is not understood, write the globs by hand"))
}

fn tagged(
	every_list: &[String],
	either_list: &[String],
	view: &RepositoryView,
) -> Result<Vec<String>, String> {
	tag_glob_list(every_list, either_list, view)
		.map_err(|tag| format!("its file type {name} has no pattern", name = tag.0))
}
