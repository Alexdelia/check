use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, prop_assert_eq, proptest};
use proptest::sample::select;

use crate::Access;
use crate::project_root::below;
use crate::test_support::{NAME_LIST, NOTHING, Sandbox, answer_list, change, look};

const DEEPEST: usize = 16;

type Lead = Option<(PathBuf, Option<PathBuf>, Option<Vec<u8>>)>;

fn lead(path: &Path) -> Lead {
	let target = fs::read_link(path).ok()?;
	Some((target, fs::canonicalize(path).ok(), fs::read(path).ok()))
}

fn way(path: &Path) -> BTreeMap<PathBuf, Lead> {
	let mut next_list = vec![path.to_path_buf()];
	let mut seen_map = BTreeMap::new();
	while let Some(current) = next_list.pop() {
		if current.components().count() > DEEPEST || seen_map.contains_key(&current) {
			continue;
		}
		for step in current.ancestors() {
			let Ok(target) = fs::read_link(step) else {
				continue;
			};
			let end = step.parent().unwrap().join(target);
			next_list.push(below(&end, current.strip_prefix(step).unwrap()));
			next_list.push(step.to_path_buf());
		}
		let found = lead(&current);
		drop(seen_map.insert(current, found));
	}
	seen_map
}

fn way_list(sandbox: &Sandbox, name_list: &[(&str, Access)]) -> Vec<BTreeMap<PathBuf, Lead>> {
	name_list
		.iter()
		.map(|(name, _)| way(&sandbox.path(name)))
		.collect()
}

proptest! {
	#![proptest_config(ProptestConfig { cases: 128, failure_persistence: None, ..ProptestConfig::default() })]

	#[test]
	fn record_falls_when_a_look_answers_something_else_and_only_then(
		before in vec(change(), 0..12),
		used in vec((select(NAME_LIST.as_slice()), select([Access::List, Access::Read, Access::Stat].as_slice())), 1..5),
		after in vec(change(), 0..4),
	) {
		let sandbox = Sandbox::new();
		for one in before {
			one.apply(&sandbox);
		}
		let use_map: BTreeMap<&str, Access> = used.into_iter().collect();
		let look_list: Vec<(&str, Access)> = use_map
			.into_iter()
			.map(|(name, wish)| (name, look(&sandbox, name, wish)))
			.collect();
		let recorded = sandbox.record(&look_list);
		let known = answer_list(&sandbox, &look_list);
		let known_way = way_list(&sandbox, &look_list);
		for one in after {
			one.apply(&sandbox);
		}
		let is_same = known
			.iter()
			.zip(answer_list(&sandbox, &look_list))
			.zip(&look_list)
			.all(|((old, new), (_, access))| {
				*old == new || (*access == Access::Absent && new == NOTHING)
			});
		let changed_list = sandbox.with_place(|place| recorded.changed_list(place)).unwrap();
		if is_same && known_way != way_list(&sandbox, &look_list) {
			return Ok(());
		}
		prop_assert_eq!(changed_list.is_empty(), is_same, "{:?} {:?}", look_list, changed_list);
	}
}
