use crate::elf::Elf;
use crate::number::{index, small, wide};
use crate::relocation::Relocation;
use crate::section::Section;
use crate::{Digest, Encoder};

pub(crate) const LONGEST: u64 = 4096;
const NO_HOLE_KIND: u32 = 0;
const WIDEST_HOLE: u64 = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aim {
	pub at: u32,
	pub is_relative: bool,
	pub shift: u64,
	pub target: AimTarget,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AimTarget {
	Name(u32),
	Print(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hole {
	pub end: u32,
	pub start: u32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Print {
	pub aim_list: Vec<Aim>,
	pub content: Digest,
	pub hole_list: Vec<Hole>,
	pub is_blank: bool,
	pub length: u32,
	pub size: u64,
}

impl Print {
	#[must_use]
	pub fn blank(size: u64) -> Self {
		Self {
			is_blank: true,
			size,
			..Self::default()
		}
	}

	#[must_use]
	pub fn is_at(&self, content: &[u8]) -> bool {
		content
			.get(..index(self.length))
			.is_some_and(|found| without_hole(found, &self.hole_list) == self.content)
	}

	#[must_use]
	pub fn new(content: &[u8], hole_list: Vec<Hole>, size: u64) -> Self {
		Self {
			aim_list: Vec::new(),
			content: without_hole(content, &hole_list),
			hole_list,
			is_blank: false,
			length: small(content.len()).unwrap_or(u32::MAX),
			size,
		}
	}
}

pub(crate) fn symbol_print(elf: &Elf<'_>, section: usize, start: u64, size: u64) -> Print {
	let holder = elf.section_list.get(section);
	if holder.is_some_and(Section::is_blank) {
		return Print::blank(size);
	}
	let content = holder.map_or(&[][..], |found| found.content);
	let length = if size == 0 {
		LONGEST
	} else {
		size.min(LONGEST)
	};
	let end = start.saturating_add(length).min(wide(content.len()));
	let place = |offset: u64| usize::try_from(offset).unwrap_or(usize::MAX);
	let part = content.get(place(start)..place(end)).unwrap_or(&[]);
	let relocation_list = elf
		.relocation_table
		.get(section)
		.map_or(&[][..], Vec::as_slice);
	let first = relocation_list
		.partition_point(|relocation| relocation.offset.saturating_add(WIDEST_HOLE) < start);
	let hole_list = relocation_list
		.iter()
		.skip(first)
		.take_while(|relocation| relocation.offset < end.saturating_add(WIDEST_HOLE))
		.filter_map(|relocation| hole(relocation, start, end))
		.collect();
	Print::new(part, hole_list, size)
}

fn hole(relocation: &Relocation, start: u64, end: u64) -> Option<Hole> {
	if relocation.kind == NO_HOLE_KIND {
		return None;
	}
	let (before, after) = touched(relocation.kind);
	let from = relocation.offset.saturating_sub(before).clamp(start, end);
	let to = relocation.offset.saturating_add(after).clamp(start, end);
	(from < to).then_some(Hole {
		end: u32::try_from(to.checked_sub(start)?).ok()?,
		start: u32::try_from(from.checked_sub(start)?).ok()?,
	})
}

const fn touched(kind: u32) -> (u64, u64) {
	match kind {
		2..=4 | 10 | 11 | 21 | 23 | 26 => (0, 4),
		9 | 22 | 34 | 41 | 42 => (4, 4),
		12 | 13 | 35 => (0, 2),
		14 | 15 => (0, 1),
		19 | 20 => (4, 12),
		_ => (0, 8),
	}
}

fn without_hole(content: &[u8], hole_list: &[Hole]) -> Digest {
	let mut found = content.to_vec();
	for hole in hole_list {
		if let Some(part) = found.get_mut(index(hole.start)..index(hole.end)) {
			part.fill(0);
		}
	}
	let mut encoder = Encoder::default();
	encoder.restart("print");
	encoder.push_byte_list(&found);
	encoder.digest()
}
