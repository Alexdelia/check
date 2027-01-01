use crate::atom_table::{Atom, AtomTable};
use crate::digest_map::DigestMap;
use crate::number::small;
use crate::{Digest, Print, Unreadable};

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

	pub(crate) fn add_print(&mut self, print: Print) -> Result<u32, Unreadable> {
		let index = small(self.table.print_list.len())?;
		self.table.print_list.push(print);
		Ok(index)
	}
}
