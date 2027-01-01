use crate::Unreadable;
use crate::elf::Elf;
use crate::layout::{Extent, Layout, Place};
use crate::number::{index, small};
use crate::relocation::Relocation;
use crate::symbol::{Symbol, SymbolPlace};
use crate::unwind::Unwind;

const COMMON_KIND: u32 = u32::MAX;
const FUNCTION_AT: u64 = 0;
const RECORD_KIND: u32 = COMMON_KIND - 1;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReferenceTarget {
	Absolute(u64),
	Atom(u32),
	Name(u32),
	Uncounted,
	Unread,
	WeakName(u32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Reference {
	pub addend: u64,
	pub is_indirect: bool,
	pub kind: u32,
	pub offset: u64,
	pub target: ReferenceTarget,
}

pub(crate) struct ReferenceTable {
	end_list: Vec<usize>,
	list: Vec<Reference>,
}

impl ReferenceTable {
	pub(crate) fn list(&self, atom: usize) -> &[Reference] {
		let start = atom
			.checked_sub(1)
			.map_or(Some(0), |before| self.end_list.get(before).copied());
		start
			.zip(self.end_list.get(atom).copied())
			.and_then(|(first, end)| self.list.get(first..end))
			.unwrap_or(&[])
	}

	pub(crate) fn new(
		elf: &Elf<'_>,
		layout: &Layout,
		unwind_list: &[Unwind],
	) -> Result<Self, Unreadable> {
		let mut table = Self {
			end_list: Vec::with_capacity(layout.extent_list.len()),
			list: Vec::new(),
		};
		let mut common_map = vec![None; layout.extent_list.len()];
		for unwind in unwind_list {
			if let Some(place) = common_map.get_mut(index(unwind.record)) {
				*place = Some(unwind.common);
			}
		}
		let mut waiting = unwind_list.iter().peekable();
		for (atom, (extent, common)) in layout.extent_list.iter().zip(common_map).enumerate() {
			table.push_extent(elf, layout, extent, common.is_some())?;
			table
				.list
				.extend(common.map(|found| fixed(COMMON_KIND, 0, found)));
			let own = small(atom)?;
			while let Some(unwind) = waiting.next_if(|unwind| unwind.function == own) {
				table
					.list
					.push(fixed(RECORD_KIND, unwind.inner, unwind.record));
			}
			table.end_list.push(table.list.len());
		}
		Ok(table)
	}

	fn push_extent(
		&mut self,
		elf: &Elf<'_>,
		layout: &Layout,
		extent: &Extent,
		is_function_known: bool,
	) -> Result<(), Unreadable> {
		let (section, start, end) = match *extent {
			Extent::Absolute(_) | Extent::Common(_) => return Ok(()),
			Extent::Record(span) | Extent::Section(span) => (span.section, span.start, span.end),
		};
		let list = elf
			.relocation_table
			.get(section)
			.ok_or(Unreadable::Broken)?;
		let first = list.partition_point(|relocation| relocation.offset < start);
		for relocation in list.iter().skip(first) {
			if relocation.offset >= end {
				break;
			}
			let offset = relocation.offset.saturating_sub(start);
			if !(is_function_known && offset == FUNCTION_AT) {
				self.list.push(reference(elf, layout, relocation, offset)?);
			}
		}
		Ok(())
	}
}

const fn fixed(kind: u32, offset: u64, atom: u32) -> Reference {
	Reference {
		addend: 0,
		is_indirect: false,
		kind,
		offset,
		target: ReferenceTarget::Atom(atom),
	}
}

fn is_own_definition(elf: &Elf<'_>, symbol: &Symbol<'_>, section: usize) -> bool {
	symbol.is_local()
		|| !symbol.is_weak()
			&& elf
				.section_list
				.get(section)
				.is_some_and(|found| !found.is_grouped())
}

pub(crate) const fn is_record(reference: &Reference) -> bool {
	reference.kind == RECORD_KIND
}

fn own_target(
	layout: &Layout,
	symbol: &Symbol<'_>,
	section: usize,
	addend: u64,
) -> (ReferenceTarget, u64) {
	let whole = symbol.value.wrapping_add(addend);
	let used = if symbol.is_section() {
		whole
	} else {
		symbol.value
	};
	match layout.place(section, used) {
		Place::Atom(spot) if symbol.is_section() => (ReferenceTarget::Atom(spot.atom), spot.inner),
		Place::Atom(spot) => (
			ReferenceTarget::Atom(spot.atom),
			spot.inner.wrapping_add(addend),
		),
		Place::Uncounted => (ReferenceTarget::Uncounted, 0),
		Place::Unread => (ReferenceTarget::Unread, whole),
	}
}

fn reference(
	elf: &Elf<'_>,
	layout: &Layout,
	relocation: &Relocation,
	offset: u64,
) -> Result<Reference, Unreadable> {
	let symbol = elf
		.symbol_list
		.get(relocation.symbol)
		.ok_or(Unreadable::Broken)?;
	let addend = relocation.addend.cast_unsigned();
	let whole = symbol.value.wrapping_add(addend);
	let (target, known_addend) = match symbol.place {
		SymbolPlace::Section(section) if is_own_definition(elf, symbol, section) => {
			own_target(layout, symbol, section, addend)
		}
		SymbolPlace::Section(section)
			if matches!(layout.place(section, symbol.value), Place::Uncounted) =>
		{
			(ReferenceTarget::Uncounted, 0)
		}
		SymbolPlace::Absolute if symbol.is_local() => (ReferenceTarget::Absolute(whole), 0),
		SymbolPlace::Undefined if symbol.name.is_empty() => (ReferenceTarget::Absolute(whole), 0),
		SymbolPlace::Absolute
		| SymbolPlace::Common
		| SymbolPlace::Section(_)
		| SymbolPlace::Undefined => (
			if symbol.place == SymbolPlace::Undefined && symbol.is_weak() {
				ReferenceTarget::WeakName(small(relocation.symbol)?)
			} else {
				ReferenceTarget::Name(small(relocation.symbol)?)
			},
			addend,
		),
	};
	Ok(Reference {
		addend: known_addend,
		is_indirect: symbol.is_indirect(),
		kind: relocation.kind,
		offset,
		target,
	})
}
