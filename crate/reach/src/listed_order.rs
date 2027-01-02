use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use object::{AtomTable, Digest, LinkedProgram, PartRole, PlacedSection};
use once::KeyEncoder;

use crate::Undecided;
use crate::anchor_map::{AnchorMap, NameMap, ambiguous, same};
use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::root::push_digest;

const EDGE_PREFIX_LIST: [&[u8]; 2] = [b"__start_", b"__stop_"];
const POINTER_SIZE: u64 = 8;

struct Element {
	align: u64,
	reach: Digest,
	size: u64,
	start: u64,
}

type SectionMap<'program> = BTreeMap<&'program [u8], Vec<&'program PlacedSection<'program>>>;

pub(crate) fn push_listed(
	encoder: &mut KeyEncoder,
	program: &LinkedProgram<'_>,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<(), Undecided> {
	let read_map = read_section_map(graph.table_list());
	if read_map.is_empty() {
		return Ok(());
	}
	if !program.has_name_table {
		return Err(Undecided::NoNameTable);
	}
	let anchor_map = AnchorMap::new(graph, |part, section| {
		part.role == PartRole::Listed && read_map.contains_key(&section)
	})?;
	let mut section_map: SectionMap<'_> = BTreeMap::new();
	for section in &program.section_list {
		section_map.entry(section.name).or_default().push(section);
	}
	let name_map = name_map(program, &read_map, &section_map);
	for (digest, name) in &read_map {
		push_digest(encoder, *digest);
		let section_list = section_map.get(name).map_or(&[][..], Vec::as_slice);
		encoder.push_count(section_list.len());
		for section in section_list {
			let element_list = element_list(section, *digest, &anchor_map, &name_map, fold)?;
			if !is_whole(program, section, &element_list) {
				return Err(ambiguous(name));
			}
			encoder.push_byte_list(&section.size.to_le_bytes());
			encoder.push_count(element_list.len());
			for element in &element_list {
				push_digest(encoder, element.reach);
			}
		}
	}
	Ok(())
}

fn element_list(
	section: &PlacedSection<'_>,
	digest: Digest,
	anchor_map: &AnchorMap<'_>,
	name_map: &NameMap<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<Vec<Element>, Undecided> {
	let end = section.address.saturating_add(section.size);
	let mut found = Vec::new();
	for (address, name_list) in name_map.range(section.address..end) {
		let first = name_list.first().map_or(&[][..], |place| place.name);
		let mut candidate_list = anchor_map.candidate_list(*address, name_list)?;
		candidate_list.retain(|candidate| candidate.section == digest);
		let reach = same(&candidate_list, fold, first)?;
		if let Some((known, held)) = candidate_list.first().zip(reach) {
			found.push(Element {
				align: known.part.align.max(1),
				reach: held,
				size: known.part.size,
				start: address.saturating_sub(known.anchor.offset),
			});
		}
	}
	found.sort_by_key(|element| (element.start, element.size));
	Ok(found)
}

fn is_blank(program: &LinkedProgram<'_>, section: &PlacedSection<'_>, gap: Range<u64>) -> bool {
	let place = |address: u64| {
		let offset = address.saturating_sub(section.address);
		usize::try_from(offset).unwrap_or(usize::MAX)
	};
	let first = program
		.relocated_list
		.partition_point(|address| address.saturating_add(POINTER_SIZE) <= gap.start);
	let is_relocated = program
		.relocated_list
		.get(first)
		.is_some_and(|address| *address < gap.end);
	let is_zero = section.content.is_empty()
		|| section
			.content
			.get(place(gap.start)..place(gap.end))
			.is_some_and(|content| content.iter().all(|byte| *byte == 0));
	gap.is_empty() || is_zero && !is_relocated
}

fn is_whole(
	program: &LinkedProgram<'_>,
	section: &PlacedSection<'_>,
	element_list: &[Element],
) -> bool {
	let mut ready = section.address;
	let mut align = 1;
	for element in element_list {
		let gap = element.start.checked_sub(ready);
		if gap.is_none_or(|size| size >= element.align)
			|| !is_blank(program, section, ready..element.start)
		{
			return false;
		}
		ready = element.start.saturating_add(element.size);
		align = element.align;
	}
	let end = section.address.saturating_add(section.size);
	end.checked_sub(ready).is_some_and(|rest| rest < align)
		&& is_blank(program, section, ready..end)
}

fn name_map<'program>(
	program: &'program LinkedProgram<'program>,
	read_map: &BTreeMap<Digest, &[u8]>,
	section_map: &SectionMap<'_>,
) -> NameMap<'program> {
	let end_map: BTreeMap<u64, u64> = read_map
		.values()
		.filter_map(|name| section_map.get(name))
		.flatten()
		.map(|section| {
			(
				section.address,
				section.address.saturating_add(section.size),
			)
		})
		.collect();
	let mut found = NameMap::new();
	for place in &program.name_list {
		let before = end_map.range(..=place.address).next_back();
		if before.is_some_and(|(_, end)| place.address < *end) {
			found.entry(place.address).or_default().push(place);
		}
	}
	found
}

fn read_section_map(table_list: &[Arc<AtomTable>]) -> BTreeMap<Digest, &[u8]> {
	let mut edge_map: BTreeMap<Digest, (Digest, &[u8])> = BTreeMap::new();
	for table in table_list {
		for part in &table.part_list {
			if part.role == PartRole::Listed {
				let section = table.text(part.section);
				for prefix in EDGE_PREFIX_LIST {
					let edge = Digest::of(&[prefix, section].concat());
					let _: Option<_> = edge_map.insert(edge, (Digest::of(section), section));
				}
			}
		}
	}
	if edge_map.is_empty() {
		return BTreeMap::new();
	}
	table_list
		.iter()
		.flat_map(|table| &table.name_list)
		.filter_map(|name| edge_map.get(name).copied())
		.collect()
}
