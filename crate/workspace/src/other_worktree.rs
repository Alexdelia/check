use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::Git;

use crate::own_path::own_path;

const BARE: &[u8] = b"bare";
const LIST_COMMAND: [&str; 3] = ["worktree", "list", "--porcelain"];
const ROOT_KEY: &[u8] = b"worktree ";

pub(crate) fn path_in_other_worktree(
	git: &Git<'static>,
	root: &Path,
	path: &Path,
) -> Option<PathBuf> {
	let (owner, relative) = root_list(git)
		.into_iter()
		.filter_map(|found| {
			let relative = own_path(&found, path)?;
			Some((found, relative))
		})
		.max_by_key(|(found, _)| found.components().count())?;
	(!is_same_folder(&owner, root)).then_some(relative)
}

fn is_same_folder(left: &Path, right: &Path) -> bool {
	left == right
		|| fs::canonicalize(left)
			.ok()
			.zip(fs::canonicalize(right).ok())
			.is_some_and(|(real_left, real_right)| real_left == real_right)
}

fn root_list(git: &Git<'static>) -> Vec<PathBuf> {
	git.call(&LIST_COMMAND)
		.map_or_default(|captured| worktree_list(&captured.stdout))
}

pub(crate) fn worktree_list(text: &[u8]) -> Vec<PathBuf> {
	let line_list: Vec<&[u8]> = text.split(|byte| *byte == b'\n').collect();
	line_list
		.split(|line| line.is_empty())
		.filter(|block| !block.contains(&BARE))
		.filter_map(|block| block.first()?.strip_prefix(ROOT_KEY))
		.map(|root| PathBuf::from(OsStr::from_bytes(root)))
		.collect()
}
