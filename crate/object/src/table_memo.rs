use crate::atom_table::{AtomKind, AtomTable, Binding, PartRole, Target};
use crate::memo_reader::{
	CODE_BIT, FLAGGED_BIT, HARNESS_BIT, INDIRECT_BIT, MemoReader, NO_PLACE, UNWIND_BIT,
};
use crate::number::index;
use crate::{AimTarget, Digest, Encoder};

const FORMAT: &[u8] = b"check-object-table-5";

fn push_anchor_list(body: &mut Encoder, table: &AtomTable) {
	body.push_count(table.anchor_list.len());
	for anchor in &table.anchor_list {
		body.push_digest(anchor.file.unwrap_or_default());
		body.push_small(anchor.name.unwrap_or(NO_PLACE));
		body.push_number(anchor.offset);
		body.push_small(anchor.part);
		body.push_small(anchor.print.unwrap_or(NO_PLACE));
	}
	body.push_count(table.print_list.len());
	for print in &table.print_list {
		body.push_count(print.aim_list.len());
		for aim in &print.aim_list {
			body.push_small(aim.at);
			body.push_tag(u8::from(aim.is_relative));
			body.push_number(aim.shift);
			let (tag, place) = match aim.target {
				AimTarget::Name(name) => (0, name),
				AimTarget::Print(at) => (1, at),
			};
			body.push_tag(tag);
			body.push_small(place);
		}
		body.push_digest(print.content);
		body.push_count(print.hole_list.len());
		for hole in &print.hole_list {
			body.push_small(hole.end);
			body.push_small(hole.start);
		}
		body.push_tag(u8::from(print.is_blank));
		body.push_small(print.length);
		body.push_number(print.size);
	}
}

fn push_atom_list(body: &mut Encoder, table: &AtomTable) {
	body.push_count(table.atom_list.len());
	for atom in &table.atom_list {
		body.push_tag(
			bit(atom.is_flagged, FLAGGED_BIT)
				| bit(atom.is_harness, HARNESS_BIT)
				| bit(atom.kind == AtomKind::Code, CODE_BIT)
				| bit(atom.kind == AtomKind::Unwind, UNWIND_BIT),
		);
		body.push_digest(atom.own);
	}
	body.push_count(table.definition_list.len());
	for definition in &table.definition_list {
		let binding = match definition.binding {
			Binding::Local => 0,
			Binding::Strong => 1,
			Binding::Weak => 2,
		};
		body.push_tag(binding | bit(definition.is_indirect, INDIRECT_BIT));
		body.push_small(definition.atom);
		body.push_small(definition.name);
		body.push_number(definition.offset);
		body.push_small(definition.print.unwrap_or(NO_PLACE));
	}
	body.push_count(table.name_list.len());
	for name in &table.name_list {
		body.push_digest(*name);
	}
}

fn push_part_list(body: &mut Encoder, table: &AtomTable) {
	body.push_count(table.part_list.len());
	for part in &table.part_list {
		body.push_tag(match part.role {
			PartRole::Listed => 0,
			PartRole::Start => 1,
		});
		body.push_number(part.align);
		body.push_small(part.atom);
		body.push_small(part.section);
		body.push_number(part.size);
	}
	body.push_count(table.sample_list.len());
	for sample in &table.sample_list {
		body.push_small(sample.atom);
		body.push_byte_list(&sample.content);
		body.push_digest(sample.rest);
		body.push_count(sample.text_list.len());
		for text in &sample.text_list {
			body.push_byte_list(text.as_bytes());
		}
	}
}

fn push_small_list(body: &mut Encoder, list: &[u32]) {
	body.push_count(list.len());
	for number in list {
		body.push_small(*number);
	}
}

const fn bit(is_set: bool, bit: u8) -> u8 {
	if is_set { bit } else { 0 }
}

fn is_whole(table: &AtomTable) -> bool {
	let has_atom = |atom: u32| index(atom) < table.atom_list.len();
	let has_name = |name: u32| index(name) < table.name_list.len();
	let has_print = |print: Option<u32>| print.is_none_or(|at| index(at) < table.print_list.len());
	table.target_end_list.len() == table.atom_list.len()
		&& table.text_end_list.len() == table.name_list.len()
		&& table.definition_list.iter().all(|definition| {
			has_atom(definition.atom) && has_name(definition.name) && has_print(definition.print)
		})
		&& table.anchor_list.iter().all(|anchor| {
			index(anchor.part) < table.part_list.len()
				&& anchor.name.is_none_or(has_name)
				&& has_print(anchor.print)
		})
		&& table
			.print_list
			.iter()
			.flat_map(|print| &print.aim_list)
			.all(|aim| match aim.target {
				AimTarget::Name(name) => has_name(name),
				AimTarget::Print(print) => has_print(Some(print)),
			})
		&& table
			.part_list
			.iter()
			.all(|part| has_atom(part.atom) && has_name(part.section))
		&& table.sample_list.iter().all(|sample| has_atom(sample.atom))
		&& table.target_list.iter().all(|target| match *target {
			Target::Atom(atom) => has_atom(atom),
			Target::Name(name) | Target::WeakName(name) => has_name(name),
		})
}

#[must_use]
pub fn table_from_memo(memo: &[u8]) -> Option<AtomTable> {
	let (head, body) = memo.strip_prefix(FORMAT)?.split_first_chunk()?;
	if Digest::from_byte_array(*head) != Digest::of(body) {
		return None;
	}
	let mut reader = MemoReader { rest: body };
	let is_archive = reader.tag()? != 0;
	let table = AtomTable {
		anchor_list: reader.list(MemoReader::anchor)?,
		print_list: reader.list(MemoReader::print)?,
		atom_list: reader.list(MemoReader::atom)?,
		definition_list: reader.list(MemoReader::definition)?,
		is_archive,
		name_list: reader.list(MemoReader::digest)?,
		part_list: reader.list(MemoReader::part)?,
		sample_list: reader.list(MemoReader::sample)?,
		target_end_list: reader.list(MemoReader::small)?,
		target_list: reader.list(MemoReader::target)?,
		text: reader.byte_list()?.to_vec(),
		text_end_list: reader.list(MemoReader::small)?,
	};
	(reader.rest.is_empty() && is_whole(&table)).then_some(table)
}

#[must_use]
pub fn table_memo(table: &AtomTable) -> Vec<u8> {
	let mut body = Encoder::default();
	body.push_tag(u8::from(table.is_archive));
	push_anchor_list(&mut body, table);
	push_atom_list(&mut body, table);
	push_part_list(&mut body, table);
	push_small_list(&mut body, &table.target_end_list);
	body.push_count(table.target_list.len());
	for target in &table.target_list {
		let (tag, place) = match *target {
			Target::Atom(atom) => (0, atom),
			Target::Name(name) => (1, name),
			Target::WeakName(name) => (2, name),
		};
		body.push_tag(tag);
		body.push_small(place);
	}
	body.push_byte_list(&table.text);
	push_small_list(&mut body, &table.text_end_list);
	[FORMAT, &body.digest().to_byte_array(), body.content()].concat()
}
