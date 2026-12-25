use std::path::{Path, PathBuf};

use crate::relative_path::{clean, relative};

#[test]
fn path_is_told_from_the_folder_of_the_tool() {
	let cases = [
		("a.lua", "", "a.lua"),
		("a.lua", ".", "a.lua"),
		("sub/a.lua", "sub", "a.lua"),
		("sub/deep/a.lua", "./sub/", "deep/a.lua"),
		("a.lua", "sub/deep", "../../a.lua"),
		("other/a.lua", "sub", "../other/a.lua"),
		("subway/a.lua", "sub", "../subway/a.lua"),
		("/etc/a.lua", "sub", "/etc/a.lua"),
	];
	for (path, folder, expected) in cases {
		assert_eq!(
			relative(Path::new(path), Path::new(folder)),
			PathBuf::from(expected),
			"{path} from {folder}"
		);
	}
}

#[test]
fn clean_path_never_climbs_over_its_root() {
	let cases = [
		("/repo/../up/a", "/up/a"),
		("/../../a", "/a"),
		("./a/./b/../c", "a/c"),
		("../a", "../a"),
		("a/../../b", "../b"),
	];
	for (path, expected) in cases {
		assert_eq!(clean(Path::new(path)), PathBuf::from(expected), "{path}");
	}
}
