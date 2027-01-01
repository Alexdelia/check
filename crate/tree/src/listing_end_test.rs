use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::folder_memory::{FolderMemory, StampDigest};
use crate::ignore_source::IgnoreSource;
use crate::index_file::IndexFile;
use crate::known_listing::ListingRound;
use crate::listing_draft::ListingDraft;
use crate::listing_end::finished;
use crate::local_file_system::{DeviceMap, IsLocal};
use crate::test_support::Repository;
use crate::tracked_folder::TrackedFolder;

fn learned(repository: &Repository, is_local: IsLocal<'_>) -> FolderMemory {
	let git = repository.git();
	let index = IndexFile::default();
	let written = fs::metadata(repository.path("local.env"))
		.unwrap()
		.modified()
		.unwrap();
	let round = ListingRound {
		begun: written.checked_add(Duration::from_secs(10)).unwrap(),
		decided_list: Vec::new(),
		device_map: DeviceMap::default(),
		git: &git,
		index: &index,
		is_local,
		root: repository.root(),
		seen_list: Vec::new(),
		source: IgnoreSource {
			git: &git,
			root: repository.root(),
			variable: &|name| repository.capture().variable(name),
		},
		tracked: TrackedFolder::of(&index),
	};
	let draft = ListingDraft::asked(&round).unwrap();
	finished(draft, &round).unwrap().1.unwrap()
}

#[test]
fn file_on_a_device_that_is_not_local_is_remembered_without_its_stamp() {
	let repository = Repository::new();
	repository.write("local.env", "1");
	let everywhere = learned(&repository, &|_| true);
	let only_folder = learned(&repository, &Path::is_dir);
	let stamp_of = |memory: &FolderMemory| memory.file(b"local.env").unwrap().stamp;
	assert_ne!(stamp_of(&everywhere), StampDigest::NONE);
	assert_eq!(stamp_of(&only_folder), StampDigest::NONE);
}
