use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use tempfile::{NamedTempFile, TempPath};

use crate::draft::{draft, dress, held, sweep, verify_writable};
use crate::plain_file::{found, is_same_file, plain_metadata, project_file};
use crate::{Applied, FileChange};

#[derive(Debug)]
pub(crate) struct ReadyChange<'change> {
	change: &'change FileChange,
	draft: NamedTempFile,
	held: Option<TempPath>,
	target: PathBuf,
}

#[derive(Debug)]
pub(crate) struct ReplacedFile<'change> {
	change: &'change FileChange,
	held: Option<TempPath>,
	target: PathBuf,
}

impl<'change> ReadyChange<'change> {
	pub(crate) fn new(change: &'change FileChange, root: &Path) -> io::Result<Option<Self>> {
		let target = root.join(&change.path);
		if project_file(root, &change.path)?.is_none() || !holds(&target, &change.judged)? {
			return Ok(None);
		}
		verify_writable(&target)?;
		let folder = target.parent().unwrap_or(root);
		sweep(folder);
		let draft = draft(folder, &change.content)?;
		let held = held(&target, folder).ok();
		Ok(Some(Self {
			change,
			draft,
			held,
			target,
		}))
	}

	pub(crate) fn replace(self) -> io::Result<Option<ReplacedFile<'change>>> {
		let Some(original) = self.unmoved()? else {
			return Ok(None);
		};
		dress(&self.draft, &original)?;
		drop(self.draft.persist(&self.target)?);
		Ok(Some(ReplacedFile {
			change: self.change,
			held: self.held,
			target: self.target,
		}))
	}

	fn unmoved(&self) -> io::Result<Option<Metadata>> {
		if !holds(&self.target, &self.change.judged)? {
			return Ok(None);
		}
		let current = plain_metadata(&self.target)?;
		let Some(held) = self.held.as_ref() else {
			return Ok(current);
		};
		let kept = plain_metadata(held)?;
		Ok(current.filter(|metadata| {
			kept.as_ref()
				.is_some_and(|other| is_same_file(metadata, other))
		}))
	}
}

impl ReplacedFile<'_> {
	pub(crate) fn settle(self) -> io::Result<Applied> {
		let Some(held) = self.held else {
			return Ok(Applied::Written);
		};
		if holds(&held, &self.change.judged)? {
			return Ok(Applied::Written);
		}
		held.persist(&self.target).map_err(|failure| {
			drop(failure.path.keep());
			failure.error
		})?;
		Ok(Applied::Moved)
	}
}

fn holds(place: &Path, judged: &[u8]) -> io::Result<bool> {
	found(fs::read(place)).map(|content| content.is_some_and(|current| current == judged))
}
