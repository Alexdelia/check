use crate::Unreadable;
use crate::elf::Elf;
use crate::number::small;
use crate::piece::{Piece, piece_list};
use crate::section::{Section, SectionRole};
use crate::symbol::SymbolPlace;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Extent {
	Absolute(u64),
	Common(Common),
	Record(Span),
	Section(Span),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Common {
	pub align: u64,
	pub size: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
	pub end: u64,
	pub section: usize,
	pub start: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
	pub atom: u32,
	pub inner: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Place {
	Atom(Spot),
	Uncounted,
	Unread,
}

pub(crate) enum SectionPlace {
	Piece { first: u32, list: Vec<Piece> },
	Uncounted,
	Unread,
	Whole(u32),
}

pub(crate) struct Layout {
	pub extent_list: Vec<Extent>,
	pub place_list: Vec<SectionPlace>,
}

impl Layout {
	pub(crate) fn add(&mut self, extent: Extent) -> Result<u32, Unreadable> {
		let atom = small(self.extent_list.len())?;
		self.extent_list.push(extent);
		Ok(atom)
	}

	fn add_section(
		&mut self,
		index: usize,
		section: &Section<'_>,
		piece_list: Option<Vec<Piece>>,
	) -> Result<SectionPlace, Unreadable> {
		match section.role() {
			SectionRole::Uncounted => return Ok(SectionPlace::Uncounted),
			SectionRole::Unread | SectionRole::Unwind => return Ok(SectionPlace::Unread),
			SectionRole::Listed | SectionRole::Loose | SectionRole::Normal | SectionRole::Start => {
			}
		}
		let Some(list) = piece_list else {
			return Ok(SectionPlace::Whole(self.add(Extent::Section(Span {
				end: section.size,
				section: index,
				start: 0,
			}))?));
		};
		let first = small(self.extent_list.len())?;
		for piece in &list {
			let _: u32 = self.add(Extent::Section(Span {
				end: piece.end,
				section: index,
				start: piece.start,
			}))?;
		}
		Ok(SectionPlace::Piece { first, list })
	}

	pub(crate) fn new(elf: &Elf<'_>) -> Result<Self, Unreadable> {
		let mut layout = Self {
			extent_list: Vec::with_capacity(elf.section_list.len()),
			place_list: Vec::with_capacity(elf.section_list.len()),
		};
		let used_list = used_offset_list(elf);
		for (index, (section, mut used)) in elf.section_list.iter().zip(used_list).enumerate() {
			let is_split = section.is_merged()
				&& elf.relocation_table.get(index).is_some_and(Vec::is_empty)
				&& section.role() == SectionRole::Normal;
			let list = is_split.then(|| piece_list(section, &mut used)).flatten();
			let place = layout.add_section(index, section, list)?;
			layout.place_list.push(place);
		}
		Ok(layout)
	}

	pub(crate) fn place(&self, section: usize, offset: u64) -> Place {
		match self.place_list.get(section) {
			None | Some(SectionPlace::Unread) => Place::Unread,
			Some(SectionPlace::Uncounted) => Place::Uncounted,
			Some(SectionPlace::Whole(atom)) => Place::Atom(Spot {
				atom: *atom,
				inner: offset,
			}),
			Some(SectionPlace::Piece { first, list }) => {
				let after = list.partition_point(|piece| piece.start <= offset);
				let place = after.checked_sub(1).and_then(|position| {
					Some(Place::Atom(Spot {
						atom: first.checked_add(u32::try_from(position).ok()?)?,
						inner: offset.checked_sub(list.get(position)?.start)?,
					}))
				});
				place.unwrap_or(Place::Unread)
			}
		}
	}
}

fn used_offset_list(elf: &Elf<'_>) -> Vec<Vec<u64>> {
	let mut found = vec![Vec::new(); elf.section_list.len()];
	let is_merged = |section: usize| {
		elf.section_list
			.get(section)
			.is_some_and(Section::is_merged)
	};
	for symbol in &elf.symbol_list {
		if let SymbolPlace::Section(section) = symbol.place
			&& !symbol.is_section()
			&& is_merged(section)
			&& let Some(list) = found.get_mut(section)
		{
			list.push(symbol.value);
		}
	}
	for relocation in elf.relocation_table.iter().flatten() {
		if let Some(symbol) = elf.symbol_list.get(relocation.symbol)
			&& let SymbolPlace::Section(section) = symbol.place
			&& symbol.is_section()
			&& is_merged(section)
			&& let Some(list) = found.get_mut(section)
		{
			list.push(symbol.value.wrapping_add_signed(relocation.addend));
		}
	}
	found
}

pub(crate) fn content<'content>(elf: &Elf<'content>, extent: &Extent) -> &'content [u8] {
	let (Extent::Record(span) | Extent::Section(span)) = *extent else {
		return &[];
	};
	let start = usize::try_from(span.start).unwrap_or(usize::MAX);
	let end = usize::try_from(span.end).unwrap_or(usize::MAX);
	let whole = elf
		.section_list
		.get(span.section)
		.and_then(|found| found.content.get(start..end.min(found.content.len())))
		.unwrap_or(&[]);
	if matches!(extent, Extent::Record(_)) {
		without_filler(whole)
	} else {
		whole
	}
}

pub(crate) const fn extent_size(extent: &Extent) -> u64 {
	match *extent {
		Extent::Absolute(_) | Extent::Record(_) => 0,
		Extent::Common(common) => common.size,
		Extent::Section(span) => span.end.saturating_sub(span.start),
	}
}

const fn without_filler(mut record: &[u8]) -> &[u8] {
	while let [rest @ .., 0] = record {
		record = rest;
	}
	record
}
