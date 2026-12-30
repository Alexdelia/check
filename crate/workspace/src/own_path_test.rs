use std::path::{Path, PathBuf};

use crate::own_path::own_path;
use crate::test_support::PlainFolder;

fn owned(folder: &PlainFolder, path: &Path) -> Option<String> {
	own_path(&folder.path("work"), path).map(|own| own.display().to_string())
}

#[test]
fn path_of_the_project_is_given_from_its_root() {
	let folder = PlainFolder::new(&[("work/dx/check.toml", ""), ("other/a", "")]);
	folder.link("alias", "work");
	folder.link("deep", "work/dx");

	for (path, own) in [
		("work/dx/check.toml", "dx/check.toml"),
		("work/./dx/../dx/check.toml", "dx/check.toml"),
		("work/gone/new.toml", "gone/new.toml"),
		("other/../work/dx/check.toml", "dx/check.toml"),
		("alias/dx/check.toml", "dx/check.toml"),
		("alias/gone/new.toml", "gone/new.toml"),
		("deep/check.toml", "dx/check.toml"),
		("deep/../dx/check.toml", "dx/check.toml"),
		("work", ""),
	] {
		assert_eq!(
			owned(&folder, &folder.path(path)).as_deref(),
			Some(own),
			"{path}"
		);
	}
}

#[test]
fn path_outside_of_the_project_is_not_its_own() {
	let folder = PlainFolder::new(&[("work/dx/check.toml", ""), ("other/a", "")]);
	folder.link("work/away", "../other");

	for path in ["other/a", "work/../other/a", "workshop/a", "gone/work/a"] {
		assert_eq!(owned(&folder, &folder.path(path)), None, "{path}");
	}
	assert_eq!(owned(&folder, &PathBuf::from("/../a")), None);
}

#[test]
fn link_of_the_project_keeps_its_own_name() {
	let folder = PlainFolder::new(&[("work/a", ""), ("other/a", "")]);
	folder.link("work/away", "../other");

	assert_eq!(
		owned(&folder, &folder.path("work/away/a")).as_deref(),
		Some("away/a")
	);
}
