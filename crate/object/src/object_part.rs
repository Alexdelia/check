use crate::atom_table::PartRole;
use crate::elf::Elf;
use crate::layout::{Layout, Place};
use crate::number::index;
use crate::reference::{ReferenceTable, ReferenceTarget};
use crate::section::SectionRole;
use crate::symbol_atom::is_of_tool;

pub(crate) struct ObjectPart<'content> {
	pub align: u64,
	pub atom: usize,
	pub place: usize,
	pub role: PartRole,
	pub section: &'content [u8],
	pub size: u64,
}

pub(crate) fn part_list<'content>(
	elf: &Elf<'content>,
	layout: &Layout,
	table: &ReferenceTable,
) -> Vec<ObjectPart<'content>> {
	let is_tool_reference = |target: &ReferenceTarget| match *target {
		ReferenceTarget::Name(symbol) | ReferenceTarget::WeakName(symbol) => {
			elf.symbol_list.get(index(symbol)).is_some_and(is_of_tool)
		}
		ReferenceTarget::Absolute(_)
		| ReferenceTarget::Atom(_)
		| ReferenceTarget::Uncounted
		| ReferenceTarget::Unread => false,
	};
	elf.section_list
		.iter()
		.enumerate()
		.filter_map(|(at, section)| {
			let role = match section.role() {
				SectionRole::Listed => PartRole::Listed,
				SectionRole::Start => PartRole::Start,
				SectionRole::Normal
				| SectionRole::Uncounted
				| SectionRole::Unread
				| SectionRole::Unwind => return None,
			};
			let Place::Atom(spot) = layout.place(at, 0) else {
				return None;
			};
			let atom = index(spot.atom);
			let reference_list = table.list(atom);
			let is_of_tool = role == PartRole::Start
				&& !reference_list.is_empty()
				&& reference_list
					.iter()
					.all(|reference| is_tool_reference(&reference.target));
			(!is_of_tool).then_some(ObjectPart {
				align: section.align,
				atom,
				place: at,
				role,
				section: section.name,
				size: section.size,
			})
		})
		.collect()
}
