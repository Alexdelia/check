use std::fs::{self, Metadata};
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use tempfile::TempPath;
use tree::DraftPage;

use crate::draft::{draft, dress, has_other_name, held, verify_writable};
use crate::plain_file::{found, is_same_file, plain_metadata, project_file};
use crate::{Applied, ApplyPlace, FileChange};

#[derive(Debug)]
pub(crate) struct ReadyChange<'change> {
	change: &'change FileChange,
	draft: TempPath,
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
	pub(crate) fn new(
		change: &'change FileChange,
		place: ApplyPlace<'_>,
		page: &DraftPage,
	) -> io::Result<ControlFlow<Applied, Self>> {
		let target = place.root.join(&change.path);
		let Some(original) = project_file(place.root, &change.path)? else {
			return Ok(ControlFlow::Break(Applied::Moved));
		};
		if !holds(&target, &change.judged)? {
			return Ok(ControlFlow::Break(Applied::Moved));
		}
		let folder = target.parent().unwrap_or(place.root);
		if has_other_name(folder, &original, place.ledger) {
			return Ok(ControlFlow::Break(Applied::HardLinked));
		}
		verify_writable(&target)?;
		let draft = draft(folder, &change.content, page)?;
		let held = held(&target, folder, page).ok();
		Ok(ControlFlow::Continue(Self {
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
		self.draft.persist(&self.target)?;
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
