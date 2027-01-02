use std::collections::BTreeMap;
use std::sync::Arc;

use crate::part::{Part, Share, is_followed};
use crate::unseen::Unseen;
use crate::watch::image_trail::ImageTrail;
use crate::watch::orphan_parent::parent_of_orphan;
use crate::watch::own_socket::tell_own_sockets;
use crate::watch::part_arena::{PartArena, PartId};

const WITHOUT_A_STARTER: &str = "nobody saw which process started a part of it";

#[derive(Debug, Default)]
pub(crate) struct PartedRun {
	pub at_work_list: Vec<(u32, usize)>,
	pub part_list: Vec<Part>,
}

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

pub(crate) fn parted_run(mut arena: PartArena, trail: &ImageTrail) -> PartedRun {
	arena.part_what_was_cut();
	find_parents(&mut arena, trail);
	join_the_undivided(&mut arena);
	let number_list = number_list(&arena);
	let name_of = |id: PartId| number_list.get(id.index()?).copied().flatten();
	let apart_list: Vec<PartId> = arena
		.id_list()
		.filter(|id| name_of(*id).is_some())
		.collect();
	share_what_nobody_started(&mut arena, &apart_list);
	tell_own_sockets(&mut arena, &apart_list);
	let (trace, look_map) = arena.take_log(PartId::OF_EVERYBODY).into_trace();
	let is_everybody_followed = is_followed(&trace);
	let shared = Arc::new(Share { look_map, trace });
	let at_work_list = apart_list
		.iter()
		.filter(|id| arena.entry(**id).is_some_and(|entry| entry.end.was_at_work))
		.filter_map(|id| name_of(*id))
		.collect();
	let part_list = apart_list
		.into_iter()
		.filter_map(|id| {
			let parent = arena.entry(id)?.parent.and_then(name_of);
			let (process, number) = name_of(id)?;
			let (own_trace, mut own_look_map) = arena.take_log(id).into_trace();
			if !is_everybody_followed {
				own_look_map.clear();
			}
			let entry = arena.entry(id)?;
			let program = &entry.program;
			Some(Part {
				argument_list: program.argument_list.clone(),
				directory: program.directory.clone(),
				is_open: entry.end.is_open,
				look_map: own_look_map,
				number,
				parent,
				process,
				shared: Arc::clone(&shared),
				trace: own_trace,
			})
		})
		.collect();
	PartedRun {
		at_work_list,
		part_list,
	}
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
