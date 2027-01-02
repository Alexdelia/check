use std::collections::BTreeSet;

use crate::watch::image_trail::ImageTrail;
use crate::watch::part_arena::{Orphan, PartArena, PartId};

pub(crate) fn parent_of_orphan(
	arena: &PartArena,
	trail: &ImageTrail,
	orphan: &Orphan,
) -> Option<PartId> {
	let home_set: BTreeSet<PartId> = trail
		.of(orphan.image)?
		.part_set
		.iter()
		.filter_map(|part| home_beside(arena, orphan, *part))
		.collect();
	home_set.first().copied().filter(|_| home_set.len() == 1)
}

fn home_beside(arena: &PartArena, orphan: &Orphan, part: PartId) -> Option<PartId> {
	if part > orphan.first && arena.entry(part)?.begins_at_a_cut() {
		return None;
	}
	let mut home = None;
	let mut current = part;
	while let Some(entry) = arena.entry(current) {
		if entry.is_apart {
			let _: &mut PartId = home.get_or_insert(current);
		}
		if let Some(other) = &entry.orphan {
			let is_as_unknown =
				other.first == orphan.first || (home.is_none() && other.image == orphan.image);
			return (!is_as_unknown).then_some(home.unwrap_or(PartId::OF_EVERYBODY));
		}
		let Some(above) = entry.parent else {
			break;
		};
		current = above;
	}
	home.or(Some(PartId::OF_EVERYBODY))
}
