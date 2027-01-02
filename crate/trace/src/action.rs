use std::iter::once;

use crate::byte_path::{is_absolute, joined};
use crate::path_log::Landing;
use crate::path_use::Moment;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Action {
	pub kind: ActionKind,
	pub path: Vec<u8>,
	pub target: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ActionKind {
	Bind,
	Connect,
	Note(Moment, bool),
	OpenAs,
	Reach,
	Refuse,
	Remove,
	Rename(Landing),
	Symlink,
}

impl ActionKind {
	pub(crate) const fn changes(self) -> bool {
		match self {
			Self::Bind | Self::Remove | Self::Rename(_) | Self::Symlink => true,
			Self::Connect | Self::OpenAs | Self::Reach | Self::Refuse => false,
			Self::Note(moment, _) => moment.changes(),
		}
	}
}

impl Action {
	pub(crate) fn changed_list(&self) -> impl Iterator<Item = &[u8]> {
		let target = self.is_rename().then_some(self.target.as_slice());
		once(self.path.as_slice()).chain(target)
	}

	pub(crate) fn is_absolute(&self) -> bool {
		is_absolute(&self.path) && (!self.is_rename() || is_absolute(&self.target))
	}

	const fn is_rename(&self) -> bool {
		matches!(self.kind, ActionKind::Rename(_))
	}

	pub(crate) const fn new(kind: ActionKind, path: Vec<u8>) -> Self {
		Self {
			kind,
			path,
			target: Vec::new(),
		}
	}

	pub(crate) const fn note(path: Vec<u8>, moment: Moment, follows: bool) -> Self {
		Self::new(ActionKind::Note(moment, follows), path)
	}

	pub(crate) fn with_target(self, target: Vec<u8>) -> Self {
		Self { target, ..self }
	}

	pub(crate) fn within(mut self, folder: &[u8]) -> Self {
		self.path = joined(folder, &self.path);
		if self.is_rename() {
			self.target = joined(folder, &self.target);
		}
		self
	}
}
