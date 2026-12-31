use std::path::{Path, PathBuf};

use tree::DraftLedger;

use crate::disk_listing::disk_listing;
use crate::test_support::PlainFolder;

#[test]
fn only_a_listed_draft_of_a_living_run_is_left_out() {
	let place = PlainFolder::new(&[("work/a", "a"), ("work/.check-2024-report", "mine")]);
	let ledger = DraftLedger::new(place.path("draft"));
	let page = ledger.page().unwrap();
	page.add(&place.path("work/.check-1-abcdef")).unwrap();
	place.write("work/.check-1-abcdef", "draft");
	let shows = |name: &str| {
		disk_listing(None, &place.path("work"), &ledger)
			.unwrap()
			.tree
			.contains(Path::new(name))
	};
	assert!(shows("a"));
	assert!(shows(".check-2024-report"));
	assert!(!shows(".check-1-abcdef"));
	drop(page);
	assert!(shows(".check-1-abcdef"));
}

#[test]
fn target_folder_of_the_checks_is_left_out() {
	let place = PlainFolder::new(&[("work/a", "a"), ("work/target/a", "a")]);
	place.write("work/target/check/lint/a", "built");
	place.write("work/target/checked", "mine");
	let tree = disk_listing(
		None,
		&place.path("work"),
		&DraftLedger::new(place.path("draft")),
	)
	.unwrap()
	.tree;

	let name_list: Vec<_> = tree.iter().map(|(path, _)| path.to_path_buf()).collect();
	assert_eq!(
		name_list,
		["a", "target/a", "target/checked"].map(PathBuf::from)
	);
}
