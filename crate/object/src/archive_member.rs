use crate::atom_table::{Anchor, AtomTable, Definition, Part, Sample, Target};
use crate::number::{index, small};
use crate::table_builder::TableBuilder;
use crate::{Aim, AimTarget, Print, Unreadable};

struct Move {
	first_atom: u32,
	first_part: u32,
	first_print: u32,
	name_list: Vec<u32>,
}

impl Move {
	fn atom(&self, atom: u32) -> Result<u32, Unreadable> {
		self.first_atom.checked_add(atom).ok_or(Unreadable::Broken)
	}

	fn name(&self, name: u32) -> Result<u32, Unreadable> {
		self.name_list
			.get(index(name))
			.copied()
			.ok_or(Unreadable::Broken)
	}

	fn new(builder: &mut TableBuilder, table: &AtomTable) -> Result<Self, Unreadable> {
		Ok(Self {
			first_atom: small(builder.table.atom_list.len())?,
			first_part: small(builder.table.part_list.len())?,
			first_print: small(builder.table.print_list.len())?,
			name_list: (0..small(table.name_list.len())?)
				.zip(&table.name_list)
				.map(|(name, id)| builder.add_name(*id, table.text(name)))
				.collect::<Result<Vec<_>, _>>()?,
		})
	}

	fn part(&self, part: u32) -> Result<u32, Unreadable> {
		self.first_part.checked_add(part).ok_or(Unreadable::Broken)
	}

	fn print(&self, print: u32) -> Result<u32, Unreadable> {
		self.first_print
			.checked_add(print)
			.ok_or(Unreadable::Broken)
	}
}

fn add_atom_list(
	builder: &mut TableBuilder,
	table: &AtomTable,
	moved: &Move,
) -> Result<(), Unreadable> {
	for (index, atom) in (0..small(table.atom_list.len())?).zip(&table.atom_list) {
		for target in table.target_list(index) {
			builder.table.target_list.push(match *target {
				Target::Atom(found) => Target::Atom(moved.atom(found)?),
				Target::Name(name) => Target::Name(moved.name(name)?),
				Target::WeakName(name) => Target::WeakName(moved.name(name)?),
			});
		}
		let _: u32 = builder.add_atom(*atom)?;
	}
	for sample in &table.sample_list {
		builder.table.sample_list.push(Sample {
			atom: moved.atom(sample.atom)?,
			..sample.clone()
		});
	}
	Ok(())
}

pub(crate) fn add_member(builder: &mut TableBuilder, table: &AtomTable) -> Result<(), Unreadable> {
	let moved = Move::new(builder, table)?;
	add_atom_list(builder, table, &moved)?;
	for definition in &table.definition_list {
		builder.table.definition_list.push(Definition {
			atom: moved.atom(definition.atom)?,
			name: moved.name(definition.name)?,
			print: definition
				.print
				.map(|print| moved.print(print))
				.transpose()?,
			..*definition
		});
	}
	for part in &table.part_list {
		builder.table.part_list.push(Part {
			atom: moved.atom(part.atom)?,
			section: moved.name(part.section)?,
			..*part
		});
	}
	for anchor in &table.anchor_list {
		builder.table.anchor_list.push(Anchor {
			name: anchor.name.map(|name| moved.name(name)).transpose()?,
			part: moved.part(anchor.part)?,
			print: anchor.print.map(|print| moved.print(print)).transpose()?,
			..*anchor
		});
	}
	for print in &table.print_list {
		let aim_list = print
			.aim_list
			.iter()
			.map(|aim| {
				Ok(Aim {
					target: match aim.target {
						AimTarget::Name(name) => AimTarget::Name(moved.name(name)?),
						AimTarget::Print(at) => AimTarget::Print(moved.print(at)?),
					},
					..*aim
				})
			})
			.collect::<Result<Vec<_>, Unreadable>>()?;
		builder.table.print_list.push(Print {
			aim_list,
			..print.clone()
		});
	}
	Ok(())
}
