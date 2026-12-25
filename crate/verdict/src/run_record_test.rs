use std::collections::BTreeMap;

use crate::RunRecord;

fn map(entry_list: &[(&str, &str)]) -> BTreeMap<String, String> {
	entry_list
		.iter()
		.map(|&(name, content)| (name.to_owned(), content.to_owned()))
		.collect()
}

#[test]
fn changed_added_and_removed_input_are_named_in_order() {
	let earlier = RunRecord {
		input_map: map(&[("a.rs", "1"), ("b.rs", "1"), ("d.rs", "1")]),
		..RunRecord::default()
	};
	let now = RunRecord {
		input_map: map(&[("a.rs", "1"), ("b.rs", "2"), ("c.rs", "1")]),
		..RunRecord::default()
	};
	assert_eq!(now.changed_input(&earlier), ["b.rs", "c.rs", "d.rs"]);
	assert_eq!(now.changed_input(&now), Vec::<String>::new());
}

#[test]
fn changed_part_is_named() {
	let earlier = RunRecord {
		part_map: map(&[("environment", "1"), ("program", "1")]),
		..RunRecord::default()
	};
	let now = RunRecord {
		part_map: map(&[("environment", "1"), ("program", "2")]),
		..RunRecord::default()
	};
	assert_eq!(now.changed_part(&earlier), ["program"]);
	assert_eq!(now.changed_input(&earlier), Vec::<String>::new());
}
