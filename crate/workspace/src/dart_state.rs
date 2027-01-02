use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tree::Tree;

const DART_TOOL: &str = ".dart_tool";
const PROJECT_FILE: &str = "pubspec.yaml";
const STATE_LIST: [&str; 3] = [
	"package_config.json",
	"package_graph.json",
	"pub/workspace_ref.json",
];

pub(crate) fn placed_dart_state(tree: &Tree, worktree: &Path, copy: &Path) -> io::Result<()> {
	let project_list = tree
		.iter()
		.filter(|(path, _)| path.file_name().is_some_and(|name| name == PROJECT_FILE))
		.filter_map(|(path, _)| path.parent());
	for project in project_list {
		for name in STATE_LIST {
			let path: PathBuf = [project, Path::new(DART_TOOL), Path::new(name)]
				.iter()
				.collect();
			if !tree.contains(&path) {
				renew(&worktree.join(&path), &copy.join(&path))?;
			}
		}
	}
	Ok(())
}

fn renew(source: &Path, place: &Path) -> io::Result<()> {
	if !source.is_file() {
		if fs::symlink_metadata(place).is_ok() {
			fs::remove_file(place)?;
		}
		return Ok(());
	}
	if let Some(folder) = place.parent() {
		fs::create_dir_all(folder)?;
	}
	fs::copy(source, place).map(drop)
}
