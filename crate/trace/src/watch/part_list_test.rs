use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::action::Action;
use crate::path_use::Moment;
use crate::watch::image_trail::{Image, ImageTrail};
use crate::watch::part_arena::{PartArena, PartId};
use crate::watch::part_list::parted_run;
use crate::watch::program::Program;
use crate::{Access, Unseen};

const COMMAND: u32 = 7;
const IMAGE: Image = Image {
	layout: [1, 2, 3],
	session: 7,
};
const MANY: usize = 20_000;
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
	let name_list: Vec<(u32, usize)> = parted_run(arena, &ImageTrail::default())
		.part_list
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
	let found = parted_run(arena, &ImageTrail::default()).part_list;
	assert_eq!(found.len(), 2);
	for part in &found {
		assert_eq!(part.access(Path::new("/a")), Some(Access::Read));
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
	let found = parted_run(arena, &trail).part_list;
	let reader_list: Vec<u32> = found
		.iter()
		.filter(|part| part.trace.access_map.contains_key(Path::new("/a")))
		.map(|part| part.process)
		.collect();
	assert_eq!(reader_list, [TWICE]);
}

#[test]
fn what_counts_for_every_part_is_kept_once() {
	let mut arena = PartArena::new(COMMAND);
	for _ in 1..2_000_usize {
		let _last = arena.add_after(PartId::OF_THE_COMMAND);
	}
	let orphan = arena.add_orphan(IMAGE, 11, program());
	for at in 0..1_000_usize {
		read(&mut arena, orphan, &format!("/{at}"));
	}
	let found = parted_run(arena, &ImageTrail::default()).part_list;
	assert_eq!(found.len(), 2_000);
	for part in &found {
		assert!(Arc::ptr_eq(&part.shared, &found[0].shared));
		assert_eq!(part.trace.access_map.len(), 0);
		assert_eq!(part.access(Path::new("/999")), Some(Access::Read));
	}
}

#[test]
fn socket_is_known_to_what_comes_after_and_below() {
	let mut arena = PartArena::new(COMMAND);
	let child = arena.add_start(PartId::OF_THE_COMMAND, TWICE, program());
	let second = arena.add_after(PartId::OF_THE_COMMAND);
	arena
		.log(PartId::OF_THE_COMMAND)
		.name_socket(true, b"/own".to_vec());
	arena.log(child).name_socket(true, b"/inner".to_vec());
	for part in [child, second] {
		for name in ["/own", "/inner", "/other"] {
			arena.log(part).name_socket(false, name.as_bytes().to_vec());
		}
	}
	let found = parted_run(arena, &ImageTrail::default()).part_list;
	let unseen_list = |process, number| {
		let part = found
			.iter()
			.find(|part| (part.process, part.number) == (process, number))
			.unwrap();
		part.trace.unseen_list.clone()
	};
	let daemon = |name: &str| Unseen::Daemon(PathBuf::from(name));
	assert_eq!(unseen_list(TWICE, 0), [daemon("/other")]);
	assert_eq!(
		unseen_list(COMMAND, 1),
		[daemon("/inner"), daemon("/other")]
	);
}

#[test]
fn many_parts_with_a_socket_end_soon() {
	let mut arena = PartArena::new(COMMAND);
	let mut last = PartId::OF_THE_COMMAND;
	for at in 0..MANY {
		let name = format!("/{at}").into_bytes();
		arena.log(last).name_socket(true, name.clone());
		last = arena.add_after(last);
		arena.log(last).name_socket(false, name);
	}
	let found = parted_run(arena, &ImageTrail::default()).part_list;
	assert_eq!(found.len(), MANY + 1);
	assert!(found.iter().all(|part| part.trace.unseen_list.is_empty()));
}

#[test]
fn cut_that_is_taken_back_leaves_no_part_in_any_order() {
	for order in [[0, 1, 2], [1, 0, 2], [2, 1, 0], [0, 2, 1]] {
		for taken_back_count in 0..=order.len() {
			let mut arena = PartArena::new(COMMAND);
			let child = arena.add_child(PartId::OF_THE_COMMAND, TWICE, program());
			let mut list = vec![child];
			for at in 0..order.len() {
				list.push(arena.add_after(list[at]));
			}
			for (at, part) in list.iter().enumerate() {
				read(&mut arena, *part, &format!("/{at}"));
			}
			for at in order.iter().take(taken_back_count) {
				arena.rejoin(list[*at], list[*at + 1]);
			}
			let found = parted_run(arena, &ImageTrail::default()).part_list;
			let left = order.len() - taken_back_count;
			let expected = if left == 0 { 1 } else { left + 2 };
			assert_eq!(found.len(), expected, "{order:?} {taken_back_count}");
			let read_count: usize = found.iter().map(|part| part.trace.access_map.len()).sum();
			assert_eq!(read_count, list.len());
		}
	}
}
