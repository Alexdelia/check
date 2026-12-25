use std::path::{Path, PathBuf};

use crate::Place;

#[derive(Debug)]
pub(crate) struct OtherRoot<'place> {
	place: &'place Place<'place>,
	recorded: &'place Path,
	root: &'place Path,
}

impl<'place> OtherRoot<'place> {
	pub(crate) fn between(
		recorded: &'place Path,
		root: &'place Path,
		place: &'place Place<'place>,
	) -> Option<Self> {
		(recorded != root).then_some(Self {
			place,
			recorded,
			root,
		})
	}

	pub(crate) fn counterpart(&self, path: &Path) -> Option<PathBuf> {
		if path.is_relative() || (self.place.fixed)(path) {
			return None;
		}
		let shared = path
			.ancestors()
			.find(|folder| self.recorded.starts_with(folder))
			.filter(|folder| folder.parent().is_some())?;
		let climb = self
			.recorded
			.strip_prefix(shared)
			.ok()?
			.components()
			.count();
		let start = self
			.root
			.ancestors()
			.nth(climb)
			.unwrap_or_else(|| Path::new("/"));
		let inside = path.strip_prefix(shared).ok()?;
		let own = if inside.as_os_str().is_empty() {
			start.to_path_buf()
		} else {
			start.join(inside)
		};
		(own != path).then_some(own)
	}
}
