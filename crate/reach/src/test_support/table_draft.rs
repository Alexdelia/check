use std::sync::Arc;

use object::{Atom, AtomKind, AtomTable, Binding, Definition, Digest, Member, Target};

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

pub(crate) fn archive(member_list: &[&[Row]]) -> Arc<AtomTable> {
	let mut found = AtomTable::default();
	for row_list in member_list {
		add_row_list(&mut found, row_list);
		found.member_list.push(Member {
			atom_end: u32::try_from(found.atom_list.len()).unwrap(),
			wanted_end: u32::try_from(found.wanted_list.len()).unwrap(),
		});
	}
	Arc::new(found)
}

pub(crate) fn table(row_list: &[Row]) -> Arc<AtomTable> {
	let mut found = AtomTable::default();
	add_row_list(&mut found, row_list);
	Arc::new(found)
}

fn add_row_list(found: &mut AtomTable, row_list: &[Row]) {
	for row in row_list {
		let atom = u32::try_from(found.atom_list.len()).unwrap();
		found.atom_list.push(Atom {
			kind: AtomKind::Code,
			is_flagged: row.is_flagged,
			is_harness: false,
			own: digest(row.content),
		});
		let name = add_name(found, row.name);
		found.definition_list.push(Definition {
			atom,
			binding: row.binding,
			is_indirect: false,
			name,
			offset: 0,
		});
		for target in row.target_list {
			let next = if let Some(weak) = target.strip_prefix('?') {
				Target::WeakName(add_name(found, weak))
			} else {
				let wanted = add_name(found, target);
				found.wanted_list.push(wanted);
				Target::Name(wanted)
			};
			found.target_list.push(next);
		}
		let end = u32::try_from(found.target_list.len()).unwrap();
		found.target_end_list.push(end);
	}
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
