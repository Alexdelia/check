use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use crate::Reader;

#[derive(Clone)]
pub(crate) struct Overlay {
	content_map: Arc<RwLock<BTreeMap<PathBuf, Vec<u8>>>>,
	reader: Reader,
}

impl Overlay {
	pub(crate) fn into_content_map(self) -> BTreeMap<PathBuf, Vec<u8>> {
		self.content_map
			.read()
			.unwrap_or_else(PoisonError::into_inner)
			.clone()
	}

	pub(crate) fn new(reader: &Reader) -> Self {
		Self {
			content_map: Arc::default(),
			reader: Arc::clone(reader),
		}
	}

	pub(crate) fn put(&self, path: PathBuf, content: Vec<u8>) {
		drop(
			self.content_map
				.write()
				.unwrap_or_else(PoisonError::into_inner)
				.insert(path, content),
		);
	}

	fn read(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
		let known = self
			.content_map
			.read()
			.unwrap_or_else(PoisonError::into_inner)
			.get(path)
			.cloned();
		known.map_or_else(|| (self.reader)(path), |content| Ok(Some(content)))
	}

	pub(crate) fn reader(&self) -> Reader {
		let overlay = self.clone();
		Arc::new(move |path| overlay.read(path))
	}
}
