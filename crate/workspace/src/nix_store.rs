use std::path::{Component, Path};

const STORE_FOLDER: &str = "/nix/store";

#[must_use]
pub fn is_in_store(path: &Path) -> bool {
	path.strip_prefix(STORE_FOLDER).is_ok_and(|inner| {
		!inner.as_os_str().is_empty()
			&& !inner
				.components()
				.any(|component| component == Component::ParentDir)
	})
}
