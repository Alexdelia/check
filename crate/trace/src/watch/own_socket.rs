use std::collections::BTreeMap;
use std::iter;

use crate::watch::part_arena::{PartArena, PartId};

type BelowMap = BTreeMap<PartId, Vec<PartId>>;
type KnownMap = BTreeMap<Vec<u8>, usize>;

enum Step {
	Enter(PartId),
	Leave(PartId),
}

fn above(arena: &PartArena, part: PartId) -> PartId {
	arena
		.entry(part)
		.and_then(|entry| entry.before.or(entry.parent))
		.map_or(PartId::OF_EVERYBODY, |known| arena.home(known))
}

fn add(arena: &PartArena, part: PartId, known_map: &mut KnownMap) {
	for name in own_socket_list(arena, part) {
		let count = known_map.entry(name.clone()).or_default();
		*count = count.saturating_add(1);
	}
}

fn forget(arena: &PartArena, part: PartId, known_map: &mut KnownMap) {
	for name in own_socket_list(arena, part) {
		if let Some(count) = known_map.get_mut(name) {
			*count = count.saturating_sub(1);
		}
	}
}

fn own_socket_list(arena: &PartArena, part: PartId) -> impl Iterator<Item = &Vec<u8>> {
	arena.known_log(part).run_log().own_socket_set().iter()
}

pub(crate) fn tell_own_sockets(arena: &mut PartArena, apart_list: &[PartId]) {
	let mut below_map = BelowMap::new();
	for part in apart_list {
		below_map
			.entry(above(arena, *part))
			.or_default()
			.push(*part);
	}
	let mut known_map = KnownMap::new();
	let mut told_list = Vec::new();
	let mut waiting = vec![Step::Enter(PartId::OF_EVERYBODY)];
	while let Some(step) = waiting.pop() {
		match step {
			Step::Enter(part) => {
				add(arena, part, &mut known_map);
				let needed = arena.known_log(part).run_log().needed_socket_list();
				let own: Vec<Vec<u8>> = needed
					.into_iter()
					.filter(|name| known_map.get(name).is_some_and(|count| *count > 0))
					.collect();
				told_list.push((part, own));
				let below = below_map.remove(&part).unwrap_or_default();
				waiting.extend(
					iter::once(Step::Leave(part)).chain(below.into_iter().map(Step::Enter)),
				);
			}
			Step::Leave(part) => forget(arena, part, &mut known_map),
		}
	}
	for (part, own) in told_list {
		arena.log(part).know_own_socket(own);
	}
}
