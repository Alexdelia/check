use capture::StepEnd;

use crate::{Part, PartedEnd};

fn end(part_list: Vec<Part>) -> PartedEnd {
	PartedEnd {
		changed_list: Vec::new(),
		end: StepEnd::Stopped,
		part_list,
	}
}

fn kept_list(end: &PartedEnd) -> Vec<(u32, usize)> {
	end.part_list
		.iter()
		.filter(|part| end.is_kept(part))
		.map(|part| (part.process, part.number))
		.collect()
}

fn part(process: u32, number: usize, parent: Option<(u32, usize)>) -> Part {
	Part {
		number,
		parent,
		process,
		..Part::default()
	}
}

#[test]
fn part_is_kept_when_it_ended_and_all_above_it_was_followed() {
	let mut found = end(vec![
		part(7, 0, None),
		part(7, 1, None),
		part(8, 0, Some((7, 0))),
		part(8, 1, Some((7, 1))),
		part(9, 0, Some((8, 1))),
		part(10, 0, Some((11, 0))),
	]);
	found.part_list[1].is_open = true;
	assert_eq!(kept_list(&found), [(7, 0), (8, 0), (8, 1), (9, 0)]);
	found.part_list[1].cut_short("lost");
	assert_eq!(kept_list(&found), [(7, 0), (8, 0)]);
}

#[test]
fn process_used_twice_ends_the_way_up() {
	let found = end(vec![part(7, 0, Some((8, 0))), part(8, 0, Some((7, 0)))]);
	assert_eq!(kept_list(&found), [(7, 0), (8, 0)]);
}

#[test]
fn part_list_out_of_step_with_the_documents_is_not_used() {
	let found = end(vec![part(7, 0, None), part(8, 0, None), part(7, 1, None)]);
	let number_list = |process, document_count| -> Option<Vec<usize>> {
		let part_list = found.part_list_of(process, document_count)?;
		Some(part_list.into_iter().map(|known| known.number).collect())
	};
	assert_eq!(number_list(7, 1), Some(vec![0, 1]));
	assert_eq!(number_list(8, 0), Some(vec![0]));
	for (process, document_count) in [(7, 0), (7, 2), (8, 1), (9, 0)] {
		assert_eq!(number_list(process, document_count), None);
	}
}
