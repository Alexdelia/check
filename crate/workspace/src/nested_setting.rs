use std::collections::BTreeSet;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use setting::{FILE_NAME, Project};

use crate::followed_link::link_target;
use crate::shown_word::shown_word;
use crate::{SettingFile, View};

const GIT_ENTRY: &str = ".git";
const SEPARATOR: &[u8] = b"/";

pub(crate) fn nested_list<'view>(view: &View<'view>) -> Vec<&'view Path> {
	view.listing
		.tree
		.iter()
		.map(|(path, _)| path)
		.filter(|path| is_nested(path) && !is_in_another_repository(view.worktree, path))
		.collect()
}

pub(crate) fn nested_warning(
	view: &View<'_>,
	project: &Project,
	file: &SettingFile,
) -> Option<String> {
	if !file.is_at_the_root() {
		return None;
	}
	let end_of = |path: &Path| link_target(view, path).ok().flatten();
	let known_set: BTreeSet<PathBuf> = project
		.source_list
		.iter()
		.flat_map(|path| [Some(path.clone()), end_of(path)])
		.flatten()
		.collect();
	let unread_list: Vec<&Path> = nested_list(view)
		.into_iter()
		.filter(|path| {
			!known_set.contains(*path)
				&& end_of(path).is_none_or(|end| !known_set.contains(&end))
				&& !project.exclude.excludes(path)
		})
		.collect();
	let (first, rest) = unread_list.split_first()?;
	let shown = first.display();
	let state = if rest.is_empty() {
		"is not read".to_owned()
	} else {
		format!("and {count} more are not read", count = rest.len())
	};
	Some(format!(
		"{shown} {state}: check --config {word}, or extend = [\"{shown}\"] in {FILE_NAME}",
		word = shown_word(first)
	))
}

fn is_in_another_repository(root: &Path, path: &Path) -> bool {
	path.ancestors()
		.skip(1)
		.filter(|folder| !folder.as_os_str().is_empty())
		.any(|folder| root.join(folder).join(GIT_ENTRY).exists())
}

fn is_nested(path: &Path) -> bool {
	path.as_os_str()
		.as_bytes()
		.strip_suffix(FILE_NAME.as_bytes())
		.is_some_and(|folder| folder.ends_with(SEPARATOR))
}
