use std::iter::repeat_n;
use std::path::{Path, PathBuf};

const ABOVE_COUNT: usize = 6;
pub const ABOVE_FOLDER: &str = "up";
pub(crate) const TREE_FOLDER: &str = "tree";

pub(crate) fn copy_folder(directory: &Path) -> PathBuf {
	let mut folder = directory.to_path_buf();
	folder.extend(repeat_n(ABOVE_FOLDER, ABOVE_COUNT));
	folder.join(TREE_FOLDER)
}
