use crate::ObjectId;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum EntryKind {
	Executable,
	File,
	Submodule,
	Symlink,
}

impl EntryKind {
	#[must_use]
	pub const fn from_mode(mode: &[u8]) -> Option<Self> {
		match mode {
			b"100644" | b"100664" => Some(Self::File),
			b"100755" => Some(Self::Executable),
			b"120000" => Some(Self::Symlink),
			b"160000" => Some(Self::Submodule),
			_ => None,
		}
	}

	#[must_use]
	pub const fn is_regular(self) -> bool {
		matches!(self, Self::Executable | Self::File)
	}
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Entry {
	pub id: ObjectId,
	pub kind: EntryKind,
}
