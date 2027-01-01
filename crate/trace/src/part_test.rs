use std::path::PathBuf;

use crate::{LookCount, Part, Unseen};

#[test]
fn part_cut_short_is_not_complete_and_counts_nothing() {
	let mut part = Part::default();
	let _: Option<LookCount> = part
		.look_map
		.insert(PathBuf::from("/a"), LookCount::default());
	part.trace
		.unseen_list
		.push(Unseen::Network("address family 9".to_owned()));
	assert!(part.is_complete());
	part.cut_short("it was stopped");
	assert!(!part.is_complete());
	assert!(part.look_map.is_empty());
}
