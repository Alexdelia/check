use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use setting::{ShellSetting, ShellSource};

use crate::View;
use crate::definition_file::is_definition;
use crate::shell_source::command_file_set;

pub(crate) fn edited_definition_warning(view: &View<'_>, setting: &ShellSetting) -> Option<String> {
	let Some(ShellSource::Command(word_list)) = &setting.source else {
		return None;
	};
	if view.is_disk {
		return None;
	}
	let edited_list: Vec<String> = definition_set(view, word_list)
		.iter()
		.filter(|path| is_edited(view, path))
		.map(|path| path.display().to_string())
		.collect();
	let verb = if edited_list.len() > 1 { "are" } else { "is" };
	(!edited_list.is_empty()).then(|| {
		format!(
			"{names} {verb} edited: judged with the environment of the worktree",
			names = edited_list.join(" ")
		)
	})
}

fn definition_set(view: &View<'_>, word_list: &[String]) -> BTreeSet<PathBuf> {
	let beside = fs::read_dir(view.worktree)
		.into_iter()
		.flatten()
		.flatten()
		.filter(|entry| entry.path().is_file())
		.map(|entry| PathBuf::from(entry.file_name()))
		.filter(|path| is_definition(word_list, path));
	command_file_set(view, word_list)
		.unwrap_or_default()
		.into_iter()
		.chain(beside)
		.collect()
}

fn is_edited(view: &View<'_>, path: &Path) -> bool {
	let on_disk = fs::read(view.worktree.join(path)).ok();
	let is_judged = view.listing.tree.get(path).is_some();
	match view.read(path) {
		Ok(judged) if is_judged => judged != on_disk,
		Ok(_) => !view.is_ignored(path).unwrap_or(true),
		Err(_) => false,
	}
}
