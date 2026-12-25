use std::fs;
use std::path::{Path, PathBuf};

use crate::HookEvent;
use crate::hook_file::{is_executable, starts_check};
use crate::legacy_file::runnable_legacy;

pub(crate) fn stopped_hook_text(folder_list: &[PathBuf], next: &Path) -> String {
	folder_list
		.iter()
		.filter(|folder| !is_same_folder(folder, next))
		.map(|folder| stopped_hook_list(folder))
		.find(|hook_list| !hook_list.is_empty())
		.map_or_default(|hook_list| {
			format!(
				"; the repair stops the hooks {hook_text}, unless each is copied to {next}/<event>.legacy first",
				hook_text = hook_list.join(", "),
				next = next.display()
			)
		})
}

fn foreign_hook(folder: &Path, event: HookEvent) -> Option<PathBuf> {
	let hook = event.hook_path(folder);
	if !is_executable(&hook) {
		return None;
	}
	if starts_check(&hook) {
		return runnable_legacy(folder, event);
	}
	Some(hook)
}

fn is_same_folder(folder: &Path, other: &Path) -> bool {
	fs::canonicalize(folder)
		.is_ok_and(|path| fs::canonicalize(other).is_ok_and(|other_path| path == other_path))
}

fn stopped_hook_list(folder: &Path) -> Vec<String> {
	HookEvent::list()
		.into_iter()
		.filter_map(|event| foreign_hook(folder, event))
		.map(|path| path.display().to_string())
		.collect()
}
