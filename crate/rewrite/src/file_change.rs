use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::slice;

use capture::parallel_map;
use tree::DraftLedger;

use crate::ready_change::{ReadyChange, ReplacedFile};

const DRAFT_THREAD_COUNT: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileChange {
	pub content: Vec<u8>,
	pub judged: Vec<u8>,
	pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Applied {
	HardLinked,
	Moved,
	Written,
}

#[derive(Clone, Copy, Debug)]
pub struct ApplyPlace<'place> {
	pub ledger: &'place DraftLedger,
	pub root: &'place Path,
}

impl FileChange {
	pub fn apply(&self, place: ApplyPlace<'_>) -> io::Result<Applied> {
		Self::apply_list(slice::from_ref(self), place)
			.pop()
			.unwrap_or(Ok(Applied::Moved))
	}

	#[must_use]
	pub fn apply_list(change_list: &[Self], place: ApplyPlace<'_>) -> Vec<io::Result<Applied>> {
		if change_list.is_empty() {
			return Vec::new();
		}
		let page = match place.ledger.page() {
			Ok(page) => page,
			Err(error) => return unlisted(change_list, &error),
		};
		parallel_map(DRAFT_THREAD_COUNT, change_list, |change| {
			ReadyChange::new(change, place, &page)
		})
		.into_iter()
		.map(|prepared| prepared.and_then(settled))
		.collect()
	}
}

fn settled(prepared: ControlFlow<Applied, ReadyChange<'_>>) -> io::Result<Applied> {
	match prepared {
		ControlFlow::Break(applied) => Ok(applied),
		ControlFlow::Continue(ready) => ready
			.replace()?
			.map_or(Ok(Applied::Moved), ReplacedFile::settle),
	}
}

fn unlisted(change_list: &[FileChange], error: &io::Error) -> Vec<io::Result<Applied>> {
	change_list
		.iter()
		.map(|_| {
			Err(io::Error::new(
				error.kind(),
				format!("cannot list its draft in the cache: {error}"),
			))
		})
		.collect()
}
