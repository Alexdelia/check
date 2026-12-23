use std::collections::BTreeSet;
use std::path::Path;

use crate::disk::is_behind_symlink;
use crate::removal::removed;
use crate::{GitError, Tree};

pub(crate) const IGNORE_FILE_NAME: &str = ".gitignore";
const MEANINGFUL_NAME_LIST: [&str; 3] = [".git", ".gitattributes", IGNORE_FILE_NAME];

pub(crate) fn remove_meaningful_leftover(root: &Path, expected: &Tree) -> Result<(), GitError> {
	let folder_set = tracked_folder_set(expected);
	for folder in &folder_set {
		if is_behind_symlink(root, &folder.join(IGNORE_FILE_NAME)) {
			continue;
		}
		for path in MEANINGFUL_NAME_LIST.map(|name| folder.join(name)) {
			if !expected.contains(&path) && !folder_set.contains(path.as_path()) {
				GitError::at(&root.join(path), removed)?;
			}
		}
	}
	Ok(())
}

fn tracked_folder_set(expected: &Tree) -> BTreeSet<&Path> {
	expected
		.iter()
		.flat_map(|(path, _)| path.ancestors().skip(1))
		.chain([Path::new("")])
		.collect()
}
