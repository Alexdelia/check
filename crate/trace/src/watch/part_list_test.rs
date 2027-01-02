use std::path::Path;
use std::sync::Arc;

use crate::Access;
use crate::action::Action;
use crate::path_use::Moment;
use crate::watch::image_trail::{Image, ImageTrail};
use crate::watch::part_arena::{PartArena, PartId};
use crate::watch::part_list::part_list;
use crate::watch::program::Program;

const COMMAND: u32 = 7;
const IMAGE: Image = Image {
	layout: [1, 2, 3],
	session: 7,
};
const TWICE: u32 = 9;

fn program() -> Arc<Program> {
	Arc::default()
}

fn read(arena: &mut PartArena, part: PartId, path: &str) {
	let action = Action::note(path.as_bytes().to_vec(), Moment::Read, true);
	arena.log(part).done(action, 1, &[]);
}

#[test]
fn number_of_a_process_id_given_out_twice_goes_on() {
	let mut arena = PartArena::new(COMMAND);
	for _ in 0_u8..2 {
		let child = arena.add_child(PartId::OF_THE_COMMAND, TWICE, program());
		let _last = arena.add_after(child);
	}
	let name_list: Vec<(u32, usize)> = part_list(arena, &ImageTrail::default())
		.iter()
		.map(|part| (part.process, part.number))
		.collect();
	assert_eq!(
		name_list,
		[(COMMAND, 0), (TWICE, 0), (TWICE, 1), (TWICE, 2), (TWICE, 3)]
	);
}

#[test]
fn orphan_without_a_trail_counts_for_every_part() {
	let mut arena = PartArena::new(COMMAND);
	let second = arena.add_start(PartId::OF_THE_COMMAND, TWICE, program());
	let orphan = arena.add_orphan(IMAGE, 11, program());
	read(&mut arena, orphan, "/a");
	read(&mut arena, second, "/b");
	let found = part_list(arena, &ImageTrail::default());
	assert_eq!(found.len(), 2);
	for part in &found {
		assert_eq!(
			part.trace.access_map.get(Path::new("/a")),
			Some(&Access::Read)
		);
	}
	assert!(!found[0].trace.access_map.contains_key(Path::new("/b")));
}

#[test]
fn orphan_of_an_orphan_goes_where_both_come_from() {
	let mut arena = PartArena::new(COMMAND);
	let second = arena.add_start(PartId::OF_THE_COMMAND, TWICE, program());
	let first = arena.add_orphan(IMAGE, 11, program());
	let last = arena.add_orphan(IMAGE, 12, program());
	read(&mut arena, last, "/a");
	let mut trail = ImageTrail::default();
	for part in [second, first, last] {
		trail.add(IMAGE, part, &program());
	}
	let found = part_list(arena, &trail);
	let reader_list: Vec<u32> = found
		.iter()
		.filter(|part| part.trace.access_map.contains_key(Path::new("/a")))
		.map(|part| part.process)
		.collect();
	assert_eq!(reader_list, [TWICE]);
}
