use std::collections::{BTreeMap, BTreeSet};

use crate::part::Part;
use crate::socket_key::SocketKey;
use crate::unseen::Unseen;
use crate::watch::image_trail::ImageTrail;
use crate::watch::orphan_parent::parent_of_orphan;
use crate::watch::part_arena::{PartArena, PartId};

const WITHOUT_A_STARTER: &str = "nobody saw which process started a part of it";

type NumberList = Vec<Option<(u32, usize)>>;

fn find_parents(arena: &mut PartArena, trail: &ImageTrail) {
	let parent_list: Vec<Option<PartId>> = arena
		.entry_list
		.iter()
		.map(|entry| {
			entry.orphan.as_ref().map_or(entry.parent, |orphan| {
				parent_of_orphan(arena, trail, orphan).or(Some(PartId::OF_EVERYBODY))
			})
		})
		.collect();
	for (entry, parent) in arena.entry_list.iter_mut().zip(parent_list) {
		entry.parent = parent;
	}
	for id in arena.id_list() {
		let home = arena
			.entry(id)
			.and_then(|entry| entry.parent)
			.map(|parent| arena.home(parent));
		if let Some(known) = arena.entry_mut(id) {
			known.parent = home;
		}
	}
}

fn join_the_undivided(arena: &mut PartArena) {
	for id in arena.id_list() {
		let home = arena.home(id);
		if home != id {
			let log = arena.take_log(id);
			arena.log(home).merge(log);
		}
	}
}

fn number_list(arena: &PartArena) -> NumberList {
	let mut next_map: BTreeMap<u32, usize> = BTreeMap::new();
	arena
		.entry_list
		.iter()
		.map(|entry| {
			(entry.is_apart).then(|| {
				let next = next_map.entry(entry.process).or_default();
				let number = *next;
				*next = number.saturating_add(1);
				(entry.process, number)
			})
		})
		.collect()
}

pub(crate) fn part_list(mut arena: PartArena, trail: &ImageTrail) -> Vec<Part> {
	find_parents(&mut arena, trail);
	join_the_undivided(&mut arena);
	let number_list = number_list(&arena);
	let name_of = |id: PartId| number_list.get(id.index()?).copied().flatten();
	let apart_list: Vec<PartId> = arena
		.id_list()
		.filter(|id| name_of(*id).is_some())
		.collect();
	share_what_nobody_started(&mut arena, &apart_list);
	let socket_list: Vec<BTreeSet<SocketKey>> = apart_list
		.iter()
		.map(|id| arena.socket_set_known_to(*id))
		.collect();
	apart_list
		.into_iter()
		.zip(socket_list)
		.filter_map(|(id, socket_set)| {
			let parent = arena.entry(id)?.parent.and_then(name_of);
			let (process, number) = name_of(id)?;
			let mut log = arena.take_log(id);
			log.know_own_socket(&socket_set);
			if arena.everybody.is_used() {
				log.merge(arena.everybody.clone());
			}
			let (trace, look_map) = log.into_trace();
			let program = &arena.entry(id)?.program;
			Some(Part {
				argument_list: program.argument_list.clone(),
				directory: program.directory.clone(),
				look_map,
				number,
				parent,
				process,
				trace,
			})
		})
		.collect()
}

fn share_what_nobody_started(arena: &mut PartArena, apart_list: &[PartId]) {
	for id in apart_list {
		let is_orphan = arena
			.entry(*id)
			.is_some_and(|entry| entry.parent == Some(PartId::OF_EVERYBODY));
		if is_orphan {
			let log = arena.log(*id).clone();
			arena.everybody.merge(log);
			arena
				.log(*id)
				.unseen(Unseen::NotFollowed(WITHOUT_A_STARTER.to_owned()));
		}
	}
}
