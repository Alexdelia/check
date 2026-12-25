use std::collections::BTreeSet;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::slice;

use capture::parallel_map;

use crate::draft::sweep;
use crate::plain_file::project_file;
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

impl FileChange {
	pub fn apply(&self, root: &Path) -> io::Result<Applied> {
		Self::apply_list(slice::from_ref(self), root)
			.pop()
			.unwrap_or(Ok(Applied::Moved))
	}

	#[must_use]
	pub fn apply_list(change_list: &[Self], root: &Path) -> Vec<io::Result<Applied>> {
		for folder in folder_set(change_list, root) {
			sweep(&folder);
		}
		parallel_map(DRAFT_THREAD_COUNT, change_list, |change| {
			ReadyChange::new(change, root)
		})
		.into_iter()
		.map(|prepared| prepared.and_then(settled))
		.collect()
	}
}

fn folder_set(change_list: &[FileChange], root: &Path) -> BTreeSet<PathBuf> {
	change_list
		.iter()
		.filter(|change| matches!(project_file(root, &change.path), Ok(Some(_))))
		.filter_map(|change| root.join(&change.path).parent().map(Path::to_path_buf))
		.collect()
}

fn settled(prepared: ControlFlow<Applied, ReadyChange<'_>>) -> io::Result<Applied> {
	match prepared {
		ControlFlow::Break(applied) => Ok(applied),
		ControlFlow::Continue(ready) => ready
			.replace()?
			.map_or(Ok(Applied::Moved), ReplacedFile::settle),
	}
}
