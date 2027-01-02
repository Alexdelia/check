use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{Access, LookCount, Part, Share, Trace, Unseen};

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

#[test]
fn part_is_what_it_did_and_what_everybody_shares() {
	let path = Path::new("/a");
	let count = |opened| LookCount {
		opened,
		..LookCount::default()
	};
	let trace = |access| Trace {
		access_map: BTreeMap::from([(path.to_path_buf(), access)]),
		..Trace::default()
	};
	let mut share = Share {
		look_map: BTreeMap::from([(path.to_path_buf(), count(1))]),
		trace: trace(Access::Read),
	};
	let mut part = Part {
		look_map: BTreeMap::from([(path.to_path_buf(), count(2))]),
		shared: Arc::new(share.clone()),
		trace: trace(Access::Stat),
		..Part::default()
	};
	assert_eq!(part.look_count(path), Some(count(3)));
	assert_eq!(part.look_count(Path::new("/b")), None);
	assert_eq!(part.access(path), Some(Access::Read));
	assert!(part.is_complete());
	share.trace.unseen_list.push(Unseen::AsyncRing);
	part.shared = Arc::new(share);
	assert!(!part.is_complete());
}
