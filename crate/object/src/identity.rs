use crate::elf::Elf;
use crate::layout::{Extent, Layout};
use crate::name::without_suffix;
use crate::number::index;
use crate::section::Section;
use crate::symbol::Symbol;
use crate::symbol_atom::{SymbolAtom, is_of_tool};
use crate::{Digest, Encoder, is_mangled};

pub(crate) fn identity_list(
	elf: &Elf<'_>,
	layout: &Layout,
	symbol_atom_list: &[SymbolAtom],
) -> Vec<Option<Digest>> {
	let mut encoder = Encoder::default();
	let file = file_identity(elf, &mut encoder);
	let mut name_table: Vec<Vec<(u64, &Symbol<'_>)>> = vec![Vec::new(); layout.extent_list.len()];
	for found in symbol_atom_list {
		if let Some(name_list) = name_table.get_mut(index(found.atom))
			&& let Some(symbol) = elf.symbol_list.get(found.symbol)
		{
			name_list.push((found.offset, symbol));
		}
	}
	layout
		.extent_list
		.iter()
		.zip(&mut name_table)
		.map(|(extent, name_list)| {
			if !is_variable(elf, extent) {
				return None;
			}
			name_list.sort_unstable_by_key(|(offset, symbol)| (*offset, symbol.name));
			encoder.restart("identity");
			for (offset, symbol) in name_list.iter() {
				encoder.push_number(*offset);
				encoder.push_byte_list(without_suffix(symbol.name));
			}
			let is_known_by_name = name_list
				.iter()
				.any(|(_, symbol)| !symbol.is_local() || is_mangled(symbol.name));
			if !is_known_by_name {
				encoder.push_digest(file);
			}
			Some(encoder.digest())
		})
		.collect()
}

fn file_identity(elf: &Elf<'_>, encoder: &mut Encoder) -> Digest {
	let mut name_list: Vec<&[u8]> = elf
		.symbol_list
		.iter()
		.filter(|symbol| !symbol.is_local() && symbol.is_defined() && !is_of_tool(symbol))
		.map(|symbol| symbol.name)
		.collect();
	name_list.sort_unstable();
	encoder.restart("file");
	for name in name_list {
		encoder.push_byte_list(name);
	}
	encoder.digest()
}

fn is_variable(elf: &Elf<'_>, extent: &Extent) -> bool {
	match *extent {
		Extent::Absolute(_) | Extent::Record(_) => false,
		Extent::Common(_) => true,
		Extent::Section(span) => elf
			.section_list
			.get(span.section)
			.is_some_and(Section::is_variable),
	}
}
