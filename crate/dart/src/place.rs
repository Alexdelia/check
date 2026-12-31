use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PackagePlace {
	pub folder: PathBuf,
	pub library: PathBuf,
}

pub(crate) fn in_project(path: &Path, root_list: &[&Path]) -> PathBuf {
	root_list
		.iter()
		.find_map(|root| path.strip_prefix(root).ok())
		.unwrap_or(path)
		.to_path_buf()
}

pub(crate) fn is_in_project(path: &Path) -> bool {
	!path.has_root() && !path.starts_with("..")
}
