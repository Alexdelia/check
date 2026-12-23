use std::path::Path;

use crate::clean_path::clean_path;

#[test]
fn dot_and_parent_are_resolved() {
	for (path, clean) in [
		("./a/../b", "b"),
		("a/./b//c/", "a/b/c"),
		("/a/../../b", "/b"),
		("../a/../../b", "../../b"),
		("a/..", "."),
		("", "."),
	] {
		assert_eq!(clean_path(Path::new(path)), Path::new(clean), "{path}");
	}
}
