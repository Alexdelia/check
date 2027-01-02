use std::fs;
use std::path::PathBuf;

use workspace::{Target, Workspace};

use crate::named_path::named_path_list;

pub(crate) fn nothing_left_text(
	workspace: &Workspace,
	repaired_list: &[PathBuf],
) -> Option<String> {
	let (Some(git), Target::Index(index_file)) = (&workspace.git, &workspace.target) else {
		return None;
	};
	if repaired_list.is_empty() {
		return None;
	}
	let head = git.head().ok().flatten()?;
	let change = git.staged_change(&head, index_file.as_deref()).ok()?;
	change.is_none().then(|| {
		format!(
			"nothing left to commit: {names} had only format errors",
			names = named_path_list(repaired_list, ", ")
		)
	})
}

pub(crate) fn partly_staged_list(workspace: &Workspace, path_list: &[PathBuf]) -> Vec<PathBuf> {
	let (Some(git), Target::Index(index_file)) = (&workspace.git, &workspace.target) else {
		return Vec::new();
	};
	let Ok(unmoved_map) =
		git.unmoved_map(index_file.as_deref(), &workspace.listing.tree, path_list)
	else {
		return Vec::new();
	};
	path_list
		.iter()
		.filter(|path| !unmoved_map.contains_key(*path))
		.filter(|path| fs::symlink_metadata(workspace.root.join(path)).is_ok())
		.cloned()
		.collect()
}
