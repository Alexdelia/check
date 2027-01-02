use crate::byte_path::{is_absolute, joined};
use crate::path_log::Landing;
use crate::path_use::Moment;
use crate::socket_key::SocketKey;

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
	Own,
	Reach,
	Refuse,
	Remove,
	Rename(Landing),
	Symlink,
	Visit,
}

impl ActionKind {
	pub(crate) const fn changes(self) -> bool {
		match self {
			Self::Bind | Self::Remove | Self::Rename(_) | Self::Symlink => true,
			Self::Connect | Self::OpenAs | Self::Own | Self::Reach | Self::Refuse | Self::Visit => {
				false
			}
			Self::Note(moment, _) => moment.changes(),
		}
	}
}

impl Action {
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

	pub(crate) fn own(key: SocketKey) -> Self {
		Self::new(ActionKind::Own, key.into_bytes())
	}

	pub(crate) fn visit(name: Vec<u8>, key: SocketKey) -> Self {
		Self::new(ActionKind::Visit, name).with_target(key.into_bytes())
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
