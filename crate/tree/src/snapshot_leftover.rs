use std::collections::BTreeSet;
use std::path::Path;

use crate::disk::is_behind_symlink;
use crate::removal::removed;
use crate::{GitError, Tree};

const ATTRIBUTE_FILE_NAME: &str = ".gitattributes";
const REPOSITORY_NAME: &str = ".git";

pub(crate) fn remove_meaningful_leftover(root: &Path, expected: &Tree) -> Result<(), GitError> {
	let folder_set = tracked_folder_set(expected);
	for folder in &folder_set {
		if is_behind_symlink(root, &folder.join(ATTRIBUTE_FILE_NAME)) {
			continue;
		}
		for path in [ATTRIBUTE_FILE_NAME, REPOSITORY_NAME].map(|name| folder.join(name)) {
			let belongs = path == Path::new(REPOSITORY_NAME)
				|| expected.contains(&path)
				|| folder_set.contains(path.as_path());
			if !belongs {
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
