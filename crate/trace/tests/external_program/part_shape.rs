use std::collections::BTreeMap;

use trace::Part;

use crate::part_model::{CountMap, Model, add_count};
use crate::project::Project;

#[derive(Debug)]
struct Row {
	count_map: CountMap,
	number: usize,
	parent: Option<usize>,
}

pub(crate) fn expected_shape(program: &str, has_document: bool, unknown_orphan_set: u32) -> String {
	let model = Model::of(program, has_document, unknown_orphan_set);
	let mut next_map: BTreeMap<usize, usize> = BTreeMap::new();
	let apart_list: Vec<usize> = (0..model.part_list.len())
		.filter(|at| model.part_list[*at].is_apart)
		.collect();
	let row_list = apart_list
		.iter()
		.map(|at| {
			let part = &model.part_list[*at];
			let next = next_map.entry(part.process).or_default();
			let number = *next;
			*next = number.saturating_add(1);
			let mut count_map = part.count_map.clone();
			for (name, count) in &model.shared_map {
				add_count(&mut count_map, *name, *count);
			}
			Row {
				count_map,
				number,
				parent: part
					.parent
					.and_then(|above| apart_list.iter().position(|known| *known == above)),
			}
		})
		.collect::<Vec<_>>();
	text_of(&row_list)
}

fn count_map_of(project: &Project, part: &Part) -> CountMap {
	let folder = project.path("folder");
	let mut count_map: CountMap = ('a'..='z')
		.filter_map(|name| {
			let count = part.look_count(&folder.join(name.to_string()))?;
			assert_eq!((count.listed, count.looked), (0, 0));
			Some((name, count.opened))
		})
		.collect();
	if let Some(count) = part.look_count(&folder).filter(|known| known.listed > 0) {
		let _: Option<u32> = count_map.insert('L', count.listed);
	}
	for name in count_map.keys().filter(|name| **name != 'L') {
		assert!(part.access(&folder.join(name.to_string())).is_some());
	}
	for path in part.trace.access_map.keys() {
		assert!(path.parent() != Some(&folder) || part.look_count(path).is_some());
	}
	count_map
}

pub(crate) fn shape(project: &Project, part_list: &[Part]) -> String {
	let row_list: Vec<Row> = part_list
		.iter()
		.map(|part| {
			assert!(part.is_complete(), "{part:?}");
			Row {
				count_map: count_map_of(project, part),
				number: part.number,
				parent: part.parent.map(|above| {
					part_list
						.iter()
						.position(|known| (known.process, known.number) == above)
						.unwrap()
				}),
			}
		})
		.collect();
	text_of(&row_list)
}

fn text_below(row_list: &[Row], parent: Option<usize>) -> String {
	let mut text_list: Vec<String> = row_list
		.iter()
		.enumerate()
		.filter(|(_, row)| row.parent == parent)
		.map(|(at, row)| {
			let look = row
				.count_map
				.iter()
				.flat_map(|(name, count)| [name.to_string(), count.to_string()])
				.collect::<String>();
			let below = text_below(row_list, Some(at));
			format!("{number}:{look}({below})", number = row.number)
		})
		.collect();
	text_list.sort();
	text_list.join(" ")
}

fn text_of(row_list: &[Row]) -> String {
	text_below(row_list, None)
}
