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

pub(crate) fn climbed(directory: &Path, path: &Path) -> PathBuf {
	let mut climbed = PathBuf::new();
	for component in directory.join(path).components() {
		match component {
			Component::CurDir => {}
			Component::ParentDir if climbed.file_name().is_some() && climbed.pop() => {}
			Component::Normal(_)
			| Component::ParentDir
			| Component::Prefix(_)
			| Component::RootDir => climbed.push(component),
		}
	}
	climbed
}
