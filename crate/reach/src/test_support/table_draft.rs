use std::sync::Arc;

use object::{Atom, AtomTable, Binding, Definition, Digest, Target};

#[derive(Clone, Copy)]
pub(crate) struct Row {
	pub binding: Binding,
	pub content: &'static str,
	pub is_flagged: bool,
	pub name: &'static str,
	pub target_list: &'static [&'static str],
}

impl Row {
	pub(crate) const fn new(
		name: &'static str,
		content: &'static str,
		target_list: &'static [&'static str],
	) -> Self {
		Self {
			binding: Binding::Strong,
			content,
			is_flagged: false,
			name,
			target_list,
		}
	}
}

pub(crate) fn digest(text: &str) -> Digest {
	Digest::of(text.as_bytes())
}

pub(crate) fn table(row_list: &[Row]) -> Arc<AtomTable> {
	let mut found = AtomTable::default();
	for (atom, row) in (0..).zip(row_list) {
		found.atom_list.push(Atom {
			is_code: true,
			is_flagged: row.is_flagged,
			is_harness: false,
			own: digest(row.content),
		});
		let name = add_name(&mut found, row.name);
		found.definition_list.push(Definition {
			atom,
			binding: row.binding,
			is_indirect: false,
			name,
			offset: 0,
		});
		for target in row.target_list {
			let next = match target.strip_prefix('?') {
				Some(weak) => Target::WeakName(add_name(&mut found, weak)),
				None => Target::Name(add_name(&mut found, target)),
			};
			found.target_list.push(next);
		}
		let end = u32::try_from(found.target_list.len()).unwrap();
		found.target_end_list.push(end);
	}
	Arc::new(found)
}

fn add_name(table: &mut AtomTable, name: &str) -> u32 {
	let id = digest(name);
	if let Some(known) = table.name_list.iter().position(|other| *other == id) {
		return u32::try_from(known).unwrap();
	}
	table.name_list.push(id);
	table.text.extend(name.as_bytes());
	table
		.text_end_list
		.push(u32::try_from(table.text.len()).unwrap());
	u32::try_from(table.name_list.len().strict_sub(1)).unwrap()
}
