use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tree::{Content, Entry, Git, WorktreeListing};

use crate::project_path::project_path;

#[derive(Clone, Copy, Debug)]
pub struct View<'view> {
	pub git: Option<&'view Git<'static>>,
	pub is_disk: bool,
	pub listing: &'view WorktreeListing,
	pub place: &'view Path,
	pub worktree: &'view Path,
}

impl View<'_> {
	fn content(&self) -> Content<'_> {
		Content::new(self.git, Some((self.place, &self.listing.tree)))
	}

	fn is_ignored(&self, path: &Path) -> io::Result<bool> {
		let Some(git) = self.git else {
			return Ok(true);
		};
		let name = path.to_str().ok_or_else(|| {
			io::Error::new(
				ErrorKind::InvalidInput,
				"the name is not UTF-8, git cannot be asked whether it ignores the file",
			)
		})?;
		Ok(git
			.call(&["check-ignore", "--quiet", "--", &format!("./{name}")])
			.is_ok())
	}

	const fn is_whole_worktree(&self) -> bool {
		self.is_disk && self.git.is_none()
	}

	fn located(&self, path: &Path) -> Option<(PathBuf, &Entry)> {
		let inner = project_path(Path::new(""), path)?;
		let entry = self.listing.tree.get(&inner)?;
		Some((inner, entry))
	}

	pub fn read(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
		if let Some((inner, entry)) = self.located(path) {
			return self.content().read(&inner, entry).map(Some);
		}
		let found = regular_content(&self.worktree.join(path))?;
		match project_path(Path::new(""), path) {
			Some(inner) if found.is_some() && !self.shows(&inner)? => Ok(None),
			_ => Ok(found),
		}
	}

	#[must_use]
	pub fn read_list(&self, path_list: &[&Path]) -> Vec<io::Result<Option<Vec<u8>>>> {
		let located_list: Vec<_> = path_list.iter().map(|path| self.located(path)).collect();
		let file_list: Vec<(&Path, &Entry)> = located_list
			.iter()
			.flatten()
			.map(|(path, entry)| (path.as_path(), *entry))
			.collect();
		let mut content_list = self.content().read_list(&file_list).into_iter();
		located_list
			.iter()
			.zip(path_list)
			.map(|(located, path)| {
				located
					.as_ref()
					.and_then(|_| content_list.next())
					.map_or_else(|| self.read(path), |content| content.map(Some))
			})
			.collect()
	}

	fn shows(&self, path: &Path) -> io::Result<bool> {
		if self.is_disk && self.place == self.worktree || self.is_whole_worktree() {
			return Ok(true);
		}
		self.is_ignored(path)
	}
}

fn regular_content(path: &Path) -> io::Result<Option<Vec<u8>>> {
	let read = fs::metadata(path).and_then(|metadata| {
		if metadata.is_file() {
			fs::read(path).map(Some)
		} else {
			Ok(None)
		}
	});
	match read {
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(None)
		}
		other => other,
	}
}
