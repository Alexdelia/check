use crate::number::wide;
use crate::section::Section;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Piece {
	pub end: u64,
	pub start: u64,
}

pub(crate) fn piece_list(section: &Section<'_>, offset_list: &mut [u64]) -> Option<Vec<Piece>> {
	offset_list.sort_unstable();
	let mut found: Vec<Piece> = Vec::new();
	let mut ready = 0;
	for offset in offset_list {
		if *offset < ready {
			continue;
		}
		let piece = if section.has_string() {
			string_at(section, ready, *offset)?
		} else {
			entry_at(section, *offset)?
		};
		ready = piece.end;
		found.push(piece);
	}
	Some(found)
}

fn entry_at(section: &Section<'_>, offset: u64) -> Option<Piece> {
	let start = offset.checked_sub(offset.checked_rem(section.entry_size)?)?;
	let end = start.checked_add(section.entry_size)?;
	(end <= wide(section.content.len())).then_some(Piece { end, start })
}

fn string_at(section: &Section<'_>, ready: u64, offset: u64) -> Option<Piece> {
	let unit = usize::try_from(section.entry_size).ok()?;
	let rest = section.content.get(usize::try_from(ready).ok()?..)?;
	let mut start = ready;
	let mut at = ready;
	for letter in rest.chunks_exact(unit) {
		at = at.checked_add(section.entry_size)?;
		if letter.iter().all(|byte| *byte == 0) {
			if offset < at {
				return Some(Piece { end: at, start });
			}
			start = at;
		}
	}
	None
}
