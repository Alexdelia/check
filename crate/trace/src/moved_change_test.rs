use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::path::Path;
use std::slice;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use proptest::bool::ANY;
use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, prop_assert, proptest};
use proptest::sample::select;
use tree::Stamp;

use crate::file_system::FileSystem;
use crate::test_support::{NAME_LIST, NOTHING, Sandbox, answer_list, change, look};
use crate::{Access, StampTable, UsedPath, listing_hash};

const MUCH_LATER: Duration = Duration::from_secs(4_000_000_000);
const REFUSED: &str = "refused";

fn first_use(path: &Path, access: Access) -> UsedPath {
	let stamp = |found: Option<Metadata>| found.map(|metadata| Stamp::of(&metadata));
	UsedPath {
		access,
		first_listing: listing_hash(path).ok(),
		first_seen: stamp(fs::metadata(path).ok())
			.or_else(|| stamp(fs::symlink_metadata(path).ok())),
		path: path.to_path_buf(),
	}
}

fn may_stay(access: Access, old: &str, new: &str) -> bool {
	if access == Access::Absent {
		return old == new || new == NOTHING;
	}
	let is_loop_that_was_cut = state_of(old) == REFUSED && new.starts_with("Some(");
	state_of(old) == state_of(new) || is_loop_that_was_cut
}

fn much_later() -> SystemTime {
	UNIX_EPOCH.checked_add(MUCH_LATER).unwrap()
}

fn state_of(answer: &str) -> &str {
	answer.split_once(' ').map_or(answer, |(_, state)| state)
}

proptest! {
	#![proptest_config(ProptestConfig { cases: 128, failure_persistence: None, ..ProptestConfig::default() })]

	#[test]
	fn path_whose_answer_differs_moved_and_untouched_ones_did_not(
		before in vec(change(), 0..12),
		used in vec((select(NAME_LIST.as_slice()), (select([Access::List, Access::Read, Access::Stat].as_slice()), ANY)), 1..5),
		after in vec(change(), 0..4),
	) {
		let sandbox = Sandbox::new();
		for one in before {
			one.apply(&sandbox);
		}
		let mut table = StampTable::open_with(sandbox.path("../none"), much_later(), |_| FileSystem::OnDisk);
		let use_map: BTreeMap<&str, (Access, bool)> = used.into_iter().collect();
		let mut look_list = Vec::new();
		for (name, (wish, is_told)) in use_map {
			let own = fs::symlink_metadata(sandbox.path(name)).ok();
			table.know(own.filter(|_| is_told).map(|found| (sandbox.path(name), Stamp::of(&found))));
			look_list.push((name, look(&sandbox, name, wish)));
		}
		let used_list: Vec<UsedPath> = look_list
			.iter()
			.map(|(name, access)| first_use(&sandbox.path(name), *access))
			.collect();
		let known = answer_list(&sandbox, &look_list);
		for one in used_list.iter().filter(|one| one.first_seen.is_some() || one.access == Access::Absent) {
			prop_assert!(table.moved_list(slice::from_ref(one), 1).is_empty(), "{:?}", one);
		}
		for one in after {
			one.apply(&sandbox);
		}
		for ((one, old), new) in used_list.iter().zip(&known).zip(answer_list(&sandbox, &look_list)) {
			let is_moved = !table.moved_list(slice::from_ref(one), 1).is_empty();
			prop_assert!(is_moved || may_stay(one.access, old, &new), "{:?} {} -> {}", one, old, new);
		}
	}
}
