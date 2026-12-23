use std::path::{Component, Path, PathBuf};

pub(crate) fn project_path(folder: &Path, relative: &Path) -> Option<PathBuf> {
	folder
		.components()
		.chain(relative.components())
		.try_fold(PathBuf::new(), |mut path, component| match component {
			Component::CurDir => Some(path),
			Component::Normal(name) => {
				path.push(name);
				Some(path)
			}
			Component::ParentDir => path.pop().then_some(path),
			Component::Prefix(_) | Component::RootDir => None,
		})
}
