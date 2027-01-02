use std::collections::BTreeSet;

use object::{Digest, LinkedProgram, PartRole, SlotTarget, without_crate_hash};
use once::KeyEncoder;

use crate::Undecided;
use crate::anchor_map::{AnchorMap, NameMap, ambiguous, is_start, same};
use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::name_origin::NameOrigin;
use crate::root::push_digest;

const CODE_SECTION_LIST: [&[u8]; 2] = [b".fini", b".init"];

pub(crate) fn push_start(
	encoder: &mut KeyEncoder,
	program: &LinkedProgram<'_>,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
	origin: &NameOrigin<'_>,
) -> Result<(), Undecided> {
	let content_list = content_list(graph, fold)?;
	encoder.push_count(content_list.len());
	for (section, reach) in &content_list {
		push_digest(encoder, *section);
		push_digest(encoder, *reach);
	}
	if !program.has_name_table {
		return if content_list.is_empty() {
			Ok(())
		} else {
			Err(Undecided::NoNameTable)
		};
	}
	let anchor_map = AnchorMap::new(graph, |part, _| is_start(part))?;
	let name_map = name_map(program);
	encoder.push_count(program.slot_list.len());
	for slot in &program.slot_list {
		encoder.push_byte_list(slot.section);
		match slot.target {
			SlotTarget::Import(name) => encoder.push_byte_list(name),
			SlotTarget::Address(address) => {
				let name_list = name_map.get(&address).map_or(&[][..], Vec::as_slice);
				let first = name_list.first().map_or(&[][..], |place| place.name);
				let candidate_list = anchor_map.candidate_list(address, name_list)?;
				if let Some(reach) = same(&candidate_list, fold, first)? {
					push_digest(encoder, reach);
				} else if !origin.is_unknown_start(name_list) {
					encoder.push_byte_list(&without_crate_hash(first));
				} else if name_list.is_empty() {
					return Err(ambiguous(slot.section));
				} else {
					return Err(origin.undecided(first));
				}
			}
		}
	}
	Ok(())
}

fn content_list(
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<Vec<(Digest, Digest)>, Undecided> {
	let mut found = Vec::new();
	for (at, table) in graph.table_list().iter().enumerate() {
		for part in table
			.part_list
			.iter()
			.filter(|part| part.role == PartRole::Start)
		{
			let section = table.text(part.section);
			if CODE_SECTION_LIST.contains(&section) {
				return Err(Undecided::StartCode(
					String::from_utf8_lossy(section).into_owned(),
				));
			}
			let node = graph.node(at, part.atom).ok_or(Undecided::TooLarge)?;
			found.push((Digest::of(section), fold.reach(node)?));
		}
	}
	found.sort_unstable();
	Ok(found)
}

fn name_map<'program>(program: &'program LinkedProgram<'program>) -> NameMap<'program> {
	let address_set: BTreeSet<u64> = program
		.slot_list
		.iter()
		.filter_map(|slot| match slot.target {
			SlotTarget::Address(address) => Some(address),
			SlotTarget::Import(_) => None,
		})
		.collect();
	let mut found = NameMap::new();
	for place in &program.name_list {
		if address_set.contains(&place.address) {
			found.entry(place.address).or_default().push(place);
		}
	}
	for name_list in found.values_mut() {
		name_list.sort_by_key(|place| place.name);
	}
	found
}
