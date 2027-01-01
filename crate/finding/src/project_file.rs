use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crate::path_index::PathIndex;

type List = dyn Fn() -> Vec<PathBuf> + Send + Sync;

#[derive(Clone)]
pub struct ProjectFile {
	index: Arc<OnceLock<PathIndex>>,
	list: Arc<List>,
}

impl ProjectFile {
	pub(crate) fn index(&self) -> &PathIndex {
		self.index.get_or_init(|| PathIndex::new((self.list)()))
	}

	#[must_use]
	pub fn list(&self) -> Vec<PathBuf> {
		(self.list)()
	}

	#[must_use]
	pub fn new<L>(list: L) -> Self
	where
		L: Fn() -> Vec<PathBuf> + Send + Sync + 'static,
	{
		Self {
			index: Arc::default(),
			list: Arc::new(list),
		}
	}
}

impl Debug for ProjectFile {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("ProjectFile")
			.field("index", &self.index)
			.finish_non_exhaustive()
	}
}
