use std::path::{Component, Path, PathBuf};

pub(crate) fn repo_or_absolute_path(text: &str) -> Result<PathBuf, String> {
	let path = Path::new(text);
	if path.is_absolute() {
		return Ok(path.to_path_buf());
	}
	repo_path(text).map_err(|cause| {
		format!("{cause}, a file outside of the repo is given by its absolute path")
	})
}

pub(crate) fn repo_path(text: &str) -> Result<PathBuf, String> {
	if text.is_empty() {
		return Err("a path must not be empty".to_owned());
	}
	Path::new(text)
		.components()
		.filter(|component| !matches!(component, Component::CurDir))
		.map(|component| match component {
			Component::Normal(name) => Ok(name),
			Component::Prefix(_)
			| Component::RootDir
			| Component::CurDir
			| Component::ParentDir => Err(format!(
				"path '{text}' must be relative to the repo root and stay inside of it"
			)),
		})
		.collect()
}
