use object::{Binding, Digest, DigestMap, PlacedName};

use crate::Link;
use crate::held_name::HeldName;
use crate::table_print::TablePrint;

pub(crate) struct KnownContent<'link> {
	name_map: DigestMap<Vec<TablePrint<'link>>>,
	start_map: DigestMap<Vec<TablePrint<'link>>>,
}

impl<'link> KnownContent<'link> {
	pub(crate) fn holds(&self, held: &HeldName<'_>, place: &PlacedName<'_>) -> bool {
		self.name_map
			.get(&Digest::of(place.name))
			.is_some_and(|known_list| {
				known_list
					.iter()
					.any(|known| known.print.size == place.size && held.fits(*known, place.address))
			})
	}

	pub(crate) fn new(link: &'link Link) -> Self {
		let mut found = Self {
			name_map: DigestMap::default(),
			start_map: DigestMap::default(),
		};
		for table in &link.known_list {
			for definition in &table.definition_list {
				if definition.binding != Binding::Local {
					let print = TablePrint::new(table, definition.print);
					push(&mut found.name_map, table.name(definition.name), print);
				}
			}
			for anchor in &table.anchor_list {
				let name = anchor.name.and_then(|name| table.name(name));
				push(
					&mut found.start_map,
					name,
					TablePrint::new(table, anchor.print),
				);
			}
		}
		found
	}

	pub(crate) fn starts(&self, held: &HeldName<'_>, place: &PlacedName<'_>) -> bool {
		self.holds(held, place)
			|| self
				.start_map
				.get(&Digest::of(place.name))
				.is_some_and(|known_list| {
					known_list
						.iter()
						.any(|known| held.fits(*known, place.address))
				})
	}
}

fn push<'link>(
	map: &mut DigestMap<Vec<TablePrint<'link>>>,
	name: Option<Digest>,
	print: Option<TablePrint<'link>>,
) {
	if let Some((known, found)) = name.zip(print) {
		map.entry(known).or_default().push(found);
	}
}
