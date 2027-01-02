use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

const MARK_LIST: [&str; 2] = ["conda-meta", "pyvenv.cfg"];

#[derive(Clone, Debug, Default)]
pub(crate) struct InstalledFolder(Arc<Mutex<BTreeMap<PathBuf, bool>>>);

impl InstalledFolder {
	pub(crate) fn is_around(&self, path: &Path, top: &Path) -> bool {
		is_marked(path)
			|| path
				.parent()
				.is_some_and(|folder| self.is_inside(folder, top))
	}

	fn is_inside(&self, folder: &Path, top: &Path) -> bool {
		if !folder.starts_with(top) {
			return false;
		}
		if let Some(known) = self.known(folder) {
			return known;
		}
		let is_inside = self.is_around(folder, top);
		let _: Option<bool> = self
			.0
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.insert(folder.to_path_buf(), is_inside);
		is_inside
	}

	fn known(&self, folder: &Path) -> Option<bool> {
		self.0
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.get(folder)
			.copied()
	}
}

fn is_marked(folder: &Path) -> bool {
	MARK_LIST.iter().any(|name| folder.join(name).exists())
}
