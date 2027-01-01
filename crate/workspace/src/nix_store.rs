use std::path::{Component, Path};

pub const STORE_FOLDER: &str = "/nix/store";

#[must_use]
pub fn is_in_store(path: &Path) -> bool {
	is_inside(Path::new(STORE_FOLDER), path)
}

pub(crate) fn is_inside(store: &Path, path: &Path) -> bool {
	path.strip_prefix(store).is_ok_and(|inner| {
		!inner.as_os_str().is_empty()
			&& !inner
				.components()
				.any(|component| component == Component::ParentDir)
	})
}
