use std::path::{Path, PathBuf};

use crate::project_path::project_path;

fn joined(folder: &str, relative: &str) -> Option<PathBuf> {
	project_path(Path::new(folder), Path::new(relative))
}

#[test]
fn path_is_resolved_below_the_root() {
	assert_eq!(joined("a/b", "../c.nix"), Some("a/c.nix".into()));
	assert_eq!(joined("a", "./b/./c/"), Some("a/b/c".into()));
	assert_eq!(joined("a", ".."), Some(PathBuf::new()));
}

#[test]
fn path_that_leaves_the_root_is_none() {
	assert_eq!(joined("a", "../../b"), None);
	assert_eq!(joined("a", "../../a/b"), None);
	assert_eq!(joined("a", "/etc"), None);
}
