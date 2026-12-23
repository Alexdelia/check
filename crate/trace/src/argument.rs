use std::borrow::Cow;

use crate::cursor::Cursor;

const CUT: &[u8] = b"...";
const DELETED: &[u8] = b"(deleted)";
const WORKING_FOLDER: &[u8] = b"AT_FDCWD";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Argument<'line> {
	pub kind: ArgumentKind,
	pub value: Cow<'line, [u8]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArgumentKind {
	CutText,
	Descriptor,
	Other,
	Text,
	WorkingFolder,
}

impl<'line> Argument<'line> {
	fn descriptor(cursor: &mut Cursor<'line>) -> Option<Self> {
		let word = cursor.word();
		if word.is_empty() || !cursor.take(b"<") {
			return None;
		}
		let value = descriptor_path(cursor)?;
		let kind = if word == WORKING_FOLDER {
			ArgumentKind::WorkingFolder
		} else {
			ArgumentKind::Descriptor
		};
		cursor.other_argument().map(|_| Self { kind, value })
	}

	pub(crate) const fn is_descriptor(&self) -> bool {
		matches!(
			self.kind,
			ArgumentKind::Descriptor | ArgumentKind::WorkingFolder
		)
	}

	pub(crate) fn parse(cursor: &mut Cursor<'line>) -> Option<Self> {
		if cursor.take(b"\"") {
			return Self::text(cursor);
		}
		let mut ahead = *cursor;
		if let Some(descriptor) = Self::descriptor(&mut ahead) {
			*cursor = ahead;
			return Some(descriptor);
		}
		cursor.other_argument().map(|text| Self {
			kind: ArgumentKind::Other,
			value: Cow::Borrowed(text),
		})
	}

	fn text(cursor: &mut Cursor<'line>) -> Option<Self> {
		let value = cursor.escaped(b'"')?;
		let kind = if cursor.take(CUT) {
			ArgumentKind::CutText
		} else {
			ArgumentKind::Text
		};
		cursor.other_argument().map(|_| Self { kind, value })
	}
}

pub(crate) fn descriptor_path<'line>(cursor: &mut Cursor<'line>) -> Option<Cow<'line, [u8]>> {
	let path = cursor.escaped(b'>')?;
	let is_deleted = cursor.take(DELETED);
	if path.starts_with(b"/") && !is_deleted {
		Some(path)
	} else {
		Some(Cow::default())
	}
}
