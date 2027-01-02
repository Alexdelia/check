use std::collections::BTreeMap;

use crate::elf::Elf;
use crate::object_part::ObjectPart;
use crate::print::symbol_print;
use crate::relocation::{POINTER_KIND, Relocation};
use crate::symbol::{Symbol, SymbolPlace};
use crate::{PartRole, Print};

pub(crate) struct ObjectAnchor<'content> {
	pub file: Option<&'content [u8]>,
	pub name: Option<&'content [u8]>,
	pub offset: u64,
	pub part: usize,
	pub place: SymbolPlace,
	pub print: Option<Print>,
	pub start: u64,
}

struct NamedPlace<'elf, 'content> {
	elf: &'elf Elf<'content>,
	file_list: Vec<usize>,
	symbol_map: BTreeMap<(usize, u64), usize>,
}

impl<'content> NamedPlace<'_, 'content> {
	fn anchor(&self, at: usize, part: usize, offset: u64) -> Option<ObjectAnchor<'content>> {
		let symbol = self.elf.symbol_list.get(at)?;
		let print = match symbol.place {
			SymbolPlace::Section(section) => {
				Some(symbol_print(self.elf, section, symbol.value, symbol.size))
			}
			SymbolPlace::Absolute | SymbolPlace::Common | SymbolPlace::Undefined => None,
		};
		Some(ObjectAnchor {
			file: symbol.is_local().then(|| self.file(at)).flatten(),
			name: Some(symbol.name),
			offset,
			part,
			place: symbol.place,
			print,
			start: symbol.value,
		})
	}

	fn file(&self, symbol: usize) -> Option<&'content [u8]> {
		let after = self.file_list.partition_point(|file| *file < symbol);
		let file = *self.file_list.get(after.checked_sub(1)?)?;
		Some(self.elf.symbol_list.get(file)?.name)
	}

	fn first(&self, section: usize) -> Option<(u64, usize)> {
		self.symbol_map
			.range((section, 0)..=(section, u64::MAX))
			.next()
			.map(|((_, offset), symbol)| (*offset, *symbol))
	}

	fn new<'elf>(elf: &'elf Elf<'content>) -> NamedPlace<'elf, 'content> {
		let mut symbol_map: BTreeMap<(usize, u64), usize> = BTreeMap::new();
		let is_better = |known: usize, symbol: &Symbol<'_>| {
			elf.symbol_list
				.get(known)
				.is_some_and(|found| found.is_local() && !symbol.is_local())
		};
		for (at, symbol) in elf.symbol_list.iter().enumerate() {
			if let SymbolPlace::Section(section) = symbol.place
				&& !symbol.is_section()
				&& !symbol.is_file()
				&& !symbol.name.is_empty()
			{
				let _: &mut usize = symbol_map
					.entry((section, symbol.value))
					.and_modify(|known| {
						if is_better(*known, symbol) {
							*known = at;
						}
					})
					.or_insert(at);
			}
		}
		NamedPlace {
			elf,
			file_list: elf
				.symbol_list
				.iter()
				.enumerate()
				.filter(|(_, symbol)| symbol.is_file())
				.map(|(at, _)| at)
				.collect(),
			symbol_map,
		}
	}

	fn target(&self, relocation: &Relocation, part: usize) -> Option<ObjectAnchor<'content>> {
		let found = self.elf.symbol_list.get(relocation.symbol)?;
		let SymbolPlace::Section(section) = found.place else {
			return self.anchor(relocation.symbol, part, relocation.offset);
		};
		let start = found.value.wrapping_add_signed(relocation.addend);
		self.symbol_map.get(&(section, start)).map_or_else(
			|| {
				Some(ObjectAnchor {
					file: None,
					name: None,
					offset: relocation.offset,
					part,
					place: found.place,
					print: Some(symbol_print(self.elf, section, start, 0)),
					start,
				})
			},
			|symbol| self.anchor(*symbol, part, relocation.offset),
		)
	}
}

pub(crate) fn anchor_list<'content>(
	elf: &Elf<'content>,
	part_list: &[ObjectPart<'content>],
) -> Vec<ObjectAnchor<'content>> {
	if part_list.is_empty() {
		return Vec::new();
	}
	let named = NamedPlace::new(elf);
	let mut found = Vec::new();
	for (at, part) in part_list.iter().enumerate() {
		match part.role {
			PartRole::Listed => found.extend(
				named
					.first(part.place)
					.and_then(|(offset, symbol)| named.anchor(symbol, at, offset)),
			),
			PartRole::Start => {
				let pointer_list = elf.relocation_table.get(part.place).into_iter().flatten();
				found.extend(
					pointer_list
						.filter(|relocation| relocation.kind == POINTER_KIND)
						.filter_map(|relocation| named.target(relocation, at)),
				);
			}
		}
	}
	found
}
