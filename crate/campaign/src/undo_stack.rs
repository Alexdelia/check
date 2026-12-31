use std::path::PathBuf;

use crate::byte_text::ByteText;
use crate::change::{Change, Manner, NewContent};
use crate::tree_state::FileState;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Before {
	pub path: PathBuf,
	pub state: Option<FileState>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct UndoStack {
	group_list: Vec<Vec<Before>>,
}

impl UndoStack {
	pub(crate) fn clear(&mut self) {
		self.group_list.clear();
	}

	pub(crate) const fn count(&self) -> usize {
		self.group_list.len()
	}

	pub(crate) fn forget(&mut self, index: usize) {
		if index >= self.group_list.len() {
			return;
		}
		let gone: Vec<PathBuf> = self
			.group_list
			.remove(index)
			.into_iter()
			.map(|before| before.path)
			.collect();
		for group in self.group_list.iter_mut().skip(index) {
			group.retain(|before| !gone.contains(&before.path));
		}
		self.group_list.retain(|group| !group.is_empty());
	}

	pub(crate) fn path_list(&self) -> Vec<PathBuf> {
		let mut found: Vec<PathBuf> = self
			.group_list
			.iter()
			.flatten()
			.map(|before| before.path.clone())
			.collect();
		found.sort_unstable();
		found.dedup();
		found
	}

	pub(crate) fn push(&mut self, group: Vec<Before>) {
		if !group.is_empty() {
			self.group_list.push(group);
		}
	}

	pub(crate) fn undo(&self, index: usize) -> Vec<Change> {
		self.group_list
			.get(index)
			.map_or_default(|group| reversed(group))
	}

	pub(crate) fn undo_all(&self) -> Vec<Change> {
		self.group_list
			.iter()
			.rev()
			.flat_map(|group| group.iter().rev())
			.map(back)
			.collect()
	}
}

fn back(before: &Before) -> Change {
	let path = ByteText::of_path(&before.path);
	match &before.state {
		Some(state) => Change::Write(NewContent {
			content: ByteText(state.content.clone()),
			is_executable: Some(state.is_executable()),
			manner: Manner::InPlace,
			path,
		}),
		None => Change::Remove(path),
	}
}

pub(crate) fn reversed(group: &[Before]) -> Vec<Change> {
	group.iter().rev().map(back).collect()
}
