use std::collections::BTreeSet;
use std::iter;
use std::path::PathBuf;

use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree, WorktreeListing};

use crate::listing_check::wrong_path_set;

fn listing(name_list: &[&str], untracked_list: &[&str]) -> WorktreeListing {
	let entry = Entry {
		id: ObjectId::of_blob(ObjectFormat::Sha1, b""),
		kind: EntryKind::File,
	};
	WorktreeListing::new(
		Tree::from_entry_list(
			name_list
				.iter()
				.map(|name| (PathBuf::from(name), entry))
				.collect(),
		),
		untracked_list.iter().map(PathBuf::from).collect(),
	)
}

fn wrong(known: &[&str], asked: &[&str]) -> BTreeSet<PathBuf> {
	wrong_path_set(|| Ok(listing(known, &[])), || Ok(listing(asked, &[]))).unwrap()
}

#[test]
fn path_the_memory_lost_or_made_up_is_named() {
	assert_eq!(wrong(&["a", "b"], &["a", "b"]), BTreeSet::new());
	assert_eq!(wrong(&["a"], &["a", "b"]), BTreeSet::from(["b".into()]));
	assert_eq!(wrong(&["a", "b"], &["a"]), BTreeSet::from(["b".into()]));
}

#[test]
fn file_taken_for_tracked_is_named() {
	let found = wrong_path_set(|| Ok(listing(&["a"], &[])), || Ok(listing(&["a"], &["a"])));
	assert_eq!(found.unwrap(), BTreeSet::from(["a".into()]));
}

#[test]
fn file_written_between_the_2_listings_is_no_difference() {
	let mut known = [&["a"][..], &["a", "b"]]
		.into_iter()
		.chain(iter::repeat(&[][..]));
	let found = wrong_path_set(
		|| Ok(listing(known.next().unwrap(), &[])),
		|| Ok(listing(&["a", "b"], &[])),
	);
	assert_eq!(found.unwrap(), BTreeSet::new());
}
