use std::path::{Component, Path, PathBuf};

pub(crate) fn clean(path: &Path) -> PathBuf {
	path.components()
		.fold(PathBuf::new(), |mut cleaned, component| {
			match component {
				Component::CurDir => {}
				Component::ParentDir if cleaned.file_name().is_some() => {
					cleaned = cleaned.parent().map_or_default(Path::to_path_buf);
				}
				Component::ParentDir if cleaned.has_root() => {}
				Component::Normal(_)
				| Component::ParentDir
				| Component::Prefix(_)
				| Component::RootDir => cleaned.push(component),
			}
			cleaned
		})
}

pub(crate) fn relative(path: &Path, folder: &Path) -> PathBuf {
	if path.is_absolute() {
		return path.to_path_buf();
	}
	let target = clean(path);
	let start = clean(folder);
	let shared = target
		.components()
		.zip(start.components())
		.take_while(|(left, right)| left == right)
		.count();
	start
		.components()
		.skip(shared)
		.map(|_| Component::ParentDir)
		.chain(target.components().skip(shared))
		.collect()
}
