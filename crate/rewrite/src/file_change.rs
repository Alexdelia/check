use std::fs::{self, Metadata};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Component, Path, PathBuf};

use tempfile::{Builder, NamedTempFile};

const DRAFT_PREFIX: &str = ".check-";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileChange {
	pub content: Vec<u8>,
	pub judged: Vec<u8>,
	pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Applied {
	Moved,
	Written,
}

impl FileChange {
	pub fn apply(&self, root: &Path) -> io::Result<Applied> {
		if self.unmoved(root)?.is_none() {
			return Ok(Applied::Moved);
		}
		let draft = self.draft(root)?;
		self.publish(root, draft)
	}

	pub(crate) fn draft(&self, root: &Path) -> io::Result<NamedTempFile> {
		let target = root.join(&self.path);
		let folder = target.parent().unwrap_or(root);
		let mut draft = Builder::new().prefix(DRAFT_PREFIX).tempfile_in(folder)?;
		draft.write_all(&self.content)?;
		Ok(draft)
	}

	pub(crate) fn publish(&self, root: &Path, draft: NamedTempFile) -> io::Result<Applied> {
		let Some(metadata) = self.unmoved(root)? else {
			return Ok(Applied::Moved);
		};
		draft.as_file().set_permissions(metadata.permissions())?;
		drop(draft.persist(root.join(&self.path))?);
		Ok(Applied::Written)
	}

	fn unmoved(&self, root: &Path) -> io::Result<Option<Metadata>> {
		let Some(metadata) = plain_file(root, &self.path)? else {
			return Ok(None);
		};
		let content = found(fs::read(root.join(&self.path)))?;
		Ok(content
			.filter(|current| *current == self.judged)
			.map(|_| metadata))
	}
}

fn found<T>(answer: io::Result<T>) -> io::Result<Option<T>> {
	match answer {
		Ok(value) => Ok(Some(value)),
		Err(cause) if matches!(cause.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(None)
		}
		Err(cause) => Err(cause),
	}
}

fn plain_file(root: &Path, path: &Path) -> io::Result<Option<Metadata>> {
	let mut place = root.to_path_buf();
	let mut last = None;
	for component in path.components() {
		if !matches!(component, Component::CurDir | Component::Normal(_)) {
			return Err(io::Error::new(
				ErrorKind::InvalidInput,
				format!("{path} leaves the project", path = path.display()),
			));
		}
		place.push(component);
		let Some(metadata) = found(fs::symlink_metadata(&place))? else {
			return Ok(None);
		};
		if metadata.is_symlink() {
			return Ok(None);
		}
		last = Some(metadata);
	}
	Ok(last.filter(Metadata::is_file))
}
