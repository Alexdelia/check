use std::iter;

use crate::atom_table::{
	Atom, AtomKind, AtomTable, Binding, Definition, Member, Part, PartRole, Sample, Target,
};
use crate::number::index;
use crate::{Digest, Encoder};

const CODE_BIT: u8 = 1;
const FLAGGED_BIT: u8 = 2;
const FORMAT: &[u8] = b"check-object-table-2";
const HARNESS_BIT: u8 = 4;
const INDIRECT_BIT: u8 = 4;
const UNWIND_BIT: u8 = 8;

struct Reader<'memo> {
	rest: &'memo [u8],
}

impl<'memo> Reader<'memo> {
	fn array<const SIZE: usize>(&mut self) -> Option<[u8; SIZE]> {
		let (first, rest) = self.rest.split_first_chunk()?;
		self.rest = rest;
		Some(*first)
	}

	fn atom(&mut self) -> Option<Atom> {
		let bit_set = self.tag()?;
		Some(Atom {
			is_flagged: bit_set & FLAGGED_BIT != 0,
			is_harness: bit_set & HARNESS_BIT != 0,
			kind: match bit_set & (CODE_BIT | UNWIND_BIT) {
				0 => AtomKind::Data,
				CODE_BIT => AtomKind::Code,
				UNWIND_BIT => AtomKind::Unwind,
				_ => return None,
			},
			own: self.digest()?,
		})
	}

	fn byte_list(&mut self) -> Option<&'memo [u8]> {
		let size = usize::try_from(self.number()?).ok()?;
		let (first, rest) = self.rest.split_at_checked(size)?;
		self.rest = rest;
		Some(first)
	}

	fn definition(&mut self) -> Option<Definition> {
		let tag = self.tag()?;
		Some(Definition {
			binding: match tag & !INDIRECT_BIT {
				0 => Binding::Local,
				1 => Binding::Strong,
				2 => Binding::Weak,
				_ => return None,
			},
			is_indirect: tag & INDIRECT_BIT != 0,
			atom: self.small()?,
			name: self.small()?,
			offset: self.number()?,
		})
	}

	fn digest(&mut self) -> Option<Digest> {
		self.array().map(Digest::from_byte_array)
	}

	fn list<Item>(&mut self, read: impl Fn(&mut Self) -> Option<Item>) -> Option<Vec<Item>> {
		let count = usize::try_from(self.number()?)
			.ok()
			.filter(|count| *count <= self.rest.len())?;
		iter::repeat_with(|| read(self)).take(count).collect()
	}

	fn member(&mut self) -> Option<Member> {
		Some(Member {
			atom_end: self.small()?,
			wanted_end: self.small()?,
		})
	}

	fn number(&mut self) -> Option<u64> {
		self.array().map(u64::from_le_bytes)
	}

	fn part(&mut self) -> Option<Part> {
		Some(Part {
			role: match self.tag()? {
				0 => PartRole::Listed,
				1 => PartRole::Loose,
				2 => PartRole::Start,
				_ => return None,
			},
			atom: self.small()?,
			section: self.small()?,
		})
	}

	fn sample(&mut self) -> Option<Sample> {
		Some(Sample {
			atom: self.small()?,
			content: self.byte_list()?.to_vec(),
			rest: self.digest()?,
			text_list: self
				.list(|reader| str::from_utf8(reader.byte_list()?).ok().map(str::to_owned))?,
		})
	}

	fn small(&mut self) -> Option<u32> {
		self.array().map(u32::from_le_bytes)
	}

	fn tag(&mut self) -> Option<u8> {
		self.array().map(|[tag]| tag)
	}

	fn target(&mut self) -> Option<Target> {
		let tag = self.tag()?;
		let place = self.small()?;
		Some(match tag {
			0 => Target::Atom(place),
			1 => Target::Name(place),
			2 => Target::WeakName(place),
			_ => return None,
		})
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
	}
	body.push_count(table.member_list.len());
	for member in &table.member_list {
		body.push_small(member.atom_end);
		body.push_small(member.wanted_end);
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
			PartRole::Loose => 1,
			PartRole::Start => 2,
		});
		body.push_small(part.atom);
		body.push_small(part.section);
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
	table.target_end_list.len() == table.atom_list.len()
		&& table.text_end_list.len() == table.name_list.len()
		&& table
			.definition_list
			.iter()
			.all(|definition| has_atom(definition.atom) && has_name(definition.name))
		&& table
			.part_list
			.iter()
			.all(|part| has_atom(part.atom) && has_name(part.section))
		&& table.sample_list.iter().all(|sample| has_atom(sample.atom))
		&& table.wanted_list.iter().all(|name| has_name(*name))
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
	let mut reader = Reader { rest: body };
	let table = AtomTable {
		atom_list: reader.list(Reader::atom)?,
		definition_list: reader.list(Reader::definition)?,
		member_list: reader.list(Reader::member)?,
		name_list: reader.list(Reader::digest)?,
		part_list: reader.list(Reader::part)?,
		sample_list: reader.list(Reader::sample)?,
		target_end_list: reader.list(Reader::small)?,
		target_list: reader.list(Reader::target)?,
		text: reader.byte_list()?.to_vec(),
		text_end_list: reader.list(Reader::small)?,
		wanted_list: reader.list(Reader::small)?,
	};
	(reader.rest.is_empty() && is_whole(&table)).then_some(table)
}

#[must_use]
pub fn table_memo(table: &AtomTable) -> Vec<u8> {
	let mut body = Encoder::default();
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
	push_small_list(&mut body, &table.wanted_list);
	[FORMAT, &body.digest().to_byte_array(), body.content()].concat()
}
