use crate::line::line_list;
use crate::no_comment::cursor::{Cursor, is_blank};

pub(super) struct Heredoc {
	delimiter: Vec<u8>,
	strips_tab: bool,
}

impl Heredoc {
	fn ends_at(&self, body: &[u8]) -> bool {
		let indentation = if self.strips_tab {
			body.iter().take_while(|byte| **byte == b'\t').count()
		} else {
			0
		};
		body.get(indentation..) == Some(self.delimiter.as_slice())
	}

	pub(super) fn len(&self, following: &[u8]) -> Option<usize> {
		let mut len = 0_usize;
		for line in line_list(following) {
			len = len
				.saturating_add(line.body.len())
				.saturating_add(line.terminator.len());
			if self.ends_at(line.body) {
				return Some(len);
			}
		}
		None
	}

	pub(super) fn read(cursor: &mut Cursor<'_>) -> Option<Self> {
		if !cursor.starts_with(b"<<") || cursor.starts_with(b"<<<") {
			return None;
		}
		cursor.advance(2);
		let strips_tab = cursor.byte() == Some(b'-');
		if strips_tab {
			cursor.advance(1);
		}
		cursor.skip_while(is_blank);
		Some(Self {
			delimiter: read_delimiter(cursor),
			strips_tab,
		})
	}
}

fn read_delimiter(cursor: &mut Cursor<'_>) -> Vec<u8> {
	let mut delimiter = Vec::new();
	let mut quote = None;
	while let Some(byte) = cursor.byte() {
		match byte {
			_ if quote == Some(byte) => quote = None,
			b'\n' => break,
			_ if quote.is_some() => delimiter.push(byte),
			b'"' | b'\'' => quote = Some(byte),
			b'\\' => {}
			_ if is_blank(byte)
				|| matches!(byte, b'(' | b')' | b'<' | b'>' | b';' | b'&' | b'|') =>
			{
				break;
			}
			_ => delimiter.push(byte),
		}
		cursor.advance(1);
	}
	delimiter
}
