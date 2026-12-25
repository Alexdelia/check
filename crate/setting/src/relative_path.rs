use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

pub(crate) fn resolved(directory: &Path, path: &Path) -> Option<PathBuf> {
	let mut name_list: Vec<&OsStr> = Vec::new();
	for component in directory.components().chain(path.components()) {
		match component {
			Component::CurDir => {}
			Component::Normal(name) => name_list.push(name),
			Component::ParentDir => {
				let _: &OsStr = name_list.pop()?;
			}
			Component::Prefix(_) | Component::RootDir => return None,
		}
	}
	Some(name_list.into_iter().collect())
}
