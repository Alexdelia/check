use crate::atom_table::{Atom, AtomTable, Definition, Member, Part, Sample, Target};
use crate::digest_map::DigestMap;
use crate::number::small;
use crate::{Digest, Unreadable};

#[derive(Default)]
pub(crate) struct TableBuilder {
	pub name_map: DigestMap<u32>,
	pub table: AtomTable,
}

impl TableBuilder {
	pub(crate) fn add_atom(&mut self, atom: Atom) -> Result<u32, Unreadable> {
		let index = small(self.table.atom_list.len())?;
		self.table.atom_list.push(atom);
		self.table
			.target_end_list
			.push(small(self.table.target_list.len())?);
		Ok(index)
	}

	pub(crate) fn add_member(&mut self, table: &AtomTable) -> Result<(), Unreadable> {
		let first = small(self.table.atom_list.len())?;
		let name_list = (0..small(table.name_list.len())?)
			.zip(&table.name_list)
			.map(|(name, id)| self.add_name(*id, table.text(name)))
			.collect::<Result<Vec<_>, _>>()?;
		let moved_atom = |atom: u32| first.checked_add(atom).ok_or(Unreadable::Broken);
		let moved_name = |name: u32| {
			usize::try_from(name)
				.ok()
				.and_then(|at| name_list.get(at).copied())
				.ok_or(Unreadable::Broken)
		};
		for (index, atom) in (0..small(table.atom_list.len())?).zip(&table.atom_list) {
			for target in table.target_list(index) {
				self.table.target_list.push(match *target {
					Target::Atom(found) => Target::Atom(moved_atom(found)?),
					Target::Name(name) => Target::Name(moved_name(name)?),
					Target::WeakName(name) => Target::WeakName(moved_name(name)?),
				});
			}
			let _: u32 = self.add_atom(*atom)?;
		}
		for definition in &table.definition_list {
			self.table.definition_list.push(Definition {
				atom: moved_atom(definition.atom)?,
				name: moved_name(definition.name)?,
				..*definition
			});
		}
		for part in &table.part_list {
			self.table.part_list.push(Part {
				atom: moved_atom(part.atom)?,
				section: moved_name(part.section)?,
				..*part
			});
		}
		for sample in &table.sample_list {
			self.table.sample_list.push(Sample {
				atom: moved_atom(sample.atom)?,
				..sample.clone()
			});
		}
		for name in &table.wanted_list {
			self.table.wanted_list.push(moved_name(*name)?);
		}
		self.table.member_list.push(Member {
			atom_end: small(self.table.atom_list.len())?,
			wanted_end: small(self.table.wanted_list.len())?,
		});
		Ok(())
	}

	pub(crate) fn add_name(&mut self, id: Digest, text: &[u8]) -> Result<u32, Unreadable> {
		if let Some(known) = self.name_map.get(&id) {
			return Ok(*known);
		}
		let index = small(self.table.name_list.len())?;
		self.table.name_list.push(id);
		self.table.text.extend_from_slice(text);
		self.table.text_end_list.push(small(self.table.text.len())?);
		let _: Option<u32> = self.name_map.insert(id, index);
		Ok(index)
	}
}
