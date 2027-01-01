use crate::aim::AimReader;
use crate::anchor::{ObjectAnchor, anchor_list};
use crate::atom_content::AtomContent;
use crate::atom_table::{
	Anchor, Atom, AtomKind, AtomTable, Binding, Definition, Part, Sample, Target,
};
use crate::closed_order::closed_order;
use crate::elf::Elf;
use crate::identity::identity_list;
use crate::kept_atom::{is_kept_list, is_told_list, open_target_list, path_list, place_list};
use crate::layout::{Extent, Layout};
use crate::number::{index, small};
use crate::object_part::{ObjectPart, part_list};
use crate::open_atom::{OpenAtom, is_code, open_atom};
use crate::print::symbol_print;
use crate::reference::{ReferenceTable, ReferenceTarget};
use crate::sample::{sample_content, text_list};
use crate::symbol::{Symbol, SymbolPlace};
use crate::symbol_atom::{SymbolAtom, flag_list, is_told, symbol_atom_list};
use crate::table_builder::TableBuilder;
use crate::unwind::unwind_list;
use crate::{Digest, Encoder, Print, Unreadable, is_mangled};

struct Writer<'elf> {
	aim_reader: AimReader,
	builder: TableBuilder,
	content: AtomContent<'elf>,
	encoder: Encoder,
	flag_list: Vec<bool>,
	open: &'elf OpenAtom,
	place_list: Vec<Option<u32>>,
}

impl Writer<'_> {
	fn place(&self, atom: usize) -> Result<u32, Unreadable> {
		self.place_list
			.get(atom)
			.copied()
			.flatten()
			.ok_or(Unreadable::Broken)
	}

	fn target(&mut self, target: ReferenceTarget) -> Result<Target, Unreadable> {
		match target {
			ReferenceTarget::Atom(atom) => self.place(index(atom)).map(Target::Atom),
			ReferenceTarget::Name(symbol) => self.told_name(symbol).map(Target::Name),
			ReferenceTarget::WeakName(symbol) => self.told_name(symbol).map(Target::WeakName),
			ReferenceTarget::Absolute(_) | ReferenceTarget::Uncounted | ReferenceTarget::Unread => {
				Err(Unreadable::Broken)
			}
		}
	}

	fn told_name(&mut self, symbol: u32) -> Result<u32, Unreadable> {
		let found = self.content.elf.symbol_list.get(index(symbol));
		let name = found.ok_or(Unreadable::Broken)?.name;
		self.builder.add_name(Digest::of(name), name)
	}

	fn write(
		&mut self,
		is_kept_list: &[bool],
		has_path: impl Fn(usize) -> bool,
	) -> Result<(), Unreadable> {
		is_kept_list
			.iter()
			.enumerate()
			.filter(|(_, is_kept)| **is_kept)
			.try_for_each(|(atom, _)| self.write_atom(atom, has_path(atom)))
	}

	fn write_anchor(&mut self, anchor: ObjectAnchor<'_>) -> Result<(), Unreadable> {
		let name = anchor
			.name
			.map(|name| self.builder.add_name(Digest::of(name), name))
			.transpose()?;
		let print = anchor
			.print
			.map(|print| self.builder.add_print(print))
			.transpose()?;
		self.builder.table.anchor_list.push(Anchor {
			file: anchor.file.map(Digest::of),
			name,
			offset: anchor.offset,
			part: small(anchor.part)?,
			print,
		});
		Ok(())
	}

	fn write_atom(&mut self, atom: usize, has_path: bool) -> Result<(), Unreadable> {
		let known = self.content.known_list.get(atom).copied().flatten();
		let (own, later_list) = known.map_or_else(
			|| self.content.digest(&mut self.encoder, atom, true),
			|digest| (digest, Vec::new()),
		);
		for target in later_list {
			let found = self.target(target)?;
			self.builder.table.target_list.push(found);
		}
		let extent = self.content.layout.extent_list.get(atom);
		let is_code = is_code(self.content.elf, extent);
		let is_harness = self.open.harness_list.get(atom) == Some(&true);
		let written = self.builder.add_atom(Atom {
			is_flagged: is_code && self.flag_list.get(atom) == Some(&true),
			is_harness,
			kind: match extent {
				Some(Extent::Record(_)) => AtomKind::Unwind,
				_ if is_code => AtomKind::Code,
				_ => AtomKind::Data,
			},
			own,
		})?;
		if !is_code
			&& has_path
			&& let Some(content) = sample_content(&self.content, atom)
		{
			self.builder.table.sample_list.push(Sample {
				atom: written,
				rest: self.content.digest(&mut self.encoder, atom, false).0,
				text_list: text_list(&self.content, atom, &content),
				content,
			});
		}
		Ok(())
	}

	fn write_definition(&mut self, found: SymbolAtom) -> Result<(), Unreadable> {
		let symbol = self
			.content
			.elf
			.symbol_list
			.get(found.symbol)
			.copied()
			.ok_or(Unreadable::Broken)?;
		let name = self
			.builder
			.add_name(Digest::of(symbol.name), symbol.name)?;
		let atom = self.place(index(found.atom))?;
		let print = definition_print(self.content.elf, &symbol)
			.map(|print| self.write_print(print, &symbol))
			.transpose()?;
		self.builder.table.definition_list.push(Definition {
			atom,
			binding: binding(&symbol),
			is_indirect: symbol.is_indirect(),
			name,
			offset: found.offset,
			print,
		});
		Ok(())
	}

	fn write_name_list(
		&mut self,
		told_list: Vec<SymbolAtom>,
		part_list: &[ObjectPart<'_>],
	) -> Result<(), Unreadable> {
		for found in told_list {
			self.write_definition(found)?;
		}
		for part in part_list {
			self.write_part(part)?;
		}
		for anchor in anchor_list(self.content.elf, part_list) {
			self.write_anchor(anchor)?;
		}
		Ok(())
	}

	fn write_part(&mut self, part: &ObjectPart<'_>) -> Result<(), Unreadable> {
		let section = self
			.builder
			.add_name(Digest::of(part.section), part.section)?;
		let atom = self.place(part.atom)?;
		self.builder.table.part_list.push(Part {
			align: part.align,
			atom,
			role: part.role,
			section,
			size: part.size,
		});
		Ok(())
	}

	fn write_print(&mut self, print: Print, symbol: &Symbol<'_>) -> Result<u32, Unreadable> {
		let SymbolPlace::Section(section) = symbol.place else {
			return self.builder.add_print(print);
		};
		let aim_list = self.aim_reader.aim_list(
			self.content.elf,
			&mut self.builder,
			section,
			(symbol.value, u64::from(print.length)),
		)?;
		self.builder.add_print(Print { aim_list, ..print })
	}
}

const fn binding(symbol: &Symbol<'_>) -> Binding {
	if symbol.is_local() {
		Binding::Local
	} else if symbol.is_weak() {
		Binding::Weak
	} else {
		Binding::Strong
	}
}

fn definition_print(elf: &Elf<'_>, symbol: &Symbol<'_>) -> Option<Print> {
	if symbol.is_local() || is_mangled(symbol.name) && !symbol.is_weak() {
		return None;
	}
	match symbol.place {
		SymbolPlace::Absolute | SymbolPlace::Undefined => None,
		SymbolPlace::Common => Some(Print::blank(symbol.size)),
		SymbolPlace::Section(section) => {
			Some(symbol_print(elf, section, symbol.value, symbol.size))
		}
	}
}

fn fold_closed(content: &mut AtomContent<'_>, encoder: &mut Encoder, is_told_list: &[bool]) {
	let is_met_later_list: Vec<bool> = is_told_list
		.iter()
		.zip(content.open_list)
		.map(|(is_told, is_open)| *is_told || *is_open)
		.collect();
	for atom in closed_order(content.table, &is_met_later_list) {
		let (digest, _) = content.digest(encoder, atom, true);
		if let Some(place) = content.known_list.get_mut(atom) {
			*place = Some(digest);
		}
	}
}

pub fn object_table(content: &[u8]) -> Result<AtomTable, Unreadable> {
	let elf = Elf::read(content)?;
	let mut layout = Layout::new(&elf)?;
	let unwind_list = unwind_list(&elf, &mut layout)?;
	let mut told_list = symbol_atom_list(&elf, &mut layout)?;
	let flag_list = flag_list(&elf, &layout, &told_list);
	let identity_list = identity_list(&elf, &layout, &told_list);
	let table = ReferenceTable::new(&elf, &layout, &unwind_list)?;
	told_list.retain(|found| elf.symbol_list.get(found.symbol).is_some_and(is_told));
	told_list.sort_by_key(|found| (found.atom, found.offset));
	let is_told_list = is_told_list(&layout, &told_list);
	let open = open_atom(&elf, &layout, &table, &told_list, &is_told_list);
	let part_list = part_list(&elf, &layout, &table);
	let mut encoder = Encoder::default();
	let mut atom_content = AtomContent {
		elf: &elf,
		identity_list: &identity_list,
		known_list: vec![None; layout.extent_list.len()],
		layout: &layout,
		open_list: &open.open_list,
		table: &table,
	};
	fold_closed(&mut atom_content, &mut encoder, &is_told_list);
	let wanted_list = told_list
		.iter()
		.map(|found| index(found.atom))
		.chain(part_list.iter().map(|part| part.atom))
		.chain(open_target_list(&open, &table));
	let is_kept_list = is_kept_list(&atom_content.known_list, &unwind_list, wanted_list);
	let mut writer = Writer {
		aim_reader: AimReader::default(),
		builder: TableBuilder::default(),
		content: atom_content,
		encoder,
		flag_list,
		open: &open,
		place_list: place_list(&is_kept_list)?,
	};
	let path_list = path_list(&elf, &told_list, is_kept_list.len());
	let has_harness = open.harness_list.contains(&true);
	writer.write(&is_kept_list, |atom| {
		has_harness || path_list.get(atom) == Some(&true)
	})?;
	writer.write_name_list(told_list, &part_list)?;
	Ok(writer.builder.table)
}
