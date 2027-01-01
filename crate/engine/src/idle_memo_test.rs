use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use clock::{Clock as _, SystemClock};
use environment::Caller;
use once::Store;
use tempfile::TempDir;
use verdict::VerdictStore;
use workspace::CacheFolder;

use crate::idle_memo::key;
use crate::idle_source_list;

#[test]
fn last_list_is_read_back_without_the_files_that_are_gone() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	let caller = Caller {
		directory: root.to_path_buf(),
		variable_map: [("CHECK_CACHE_DIR".into(), root.join("cache").into())].into(),
		..Caller::default()
	};
	let cache = CacheFolder::find(&caller).unwrap().unwrap();
	let now = SystemClock::start().now();
	fs::write(root.join("kept.rs"), "").unwrap();

	assert_eq!(idle_source_list(&cache, root, now).unwrap(), None);
	VerdictStore::new(Store::open(&cache.verdict()))
		.keep_path_set(
			&key(root),
			&BTreeSet::from(["gone.rs", "kept.rs"].map(PathBuf::from)),
		)
		.unwrap();

	assert_eq!(
		idle_source_list(&cache, root, now).unwrap(),
		Some(vec![PathBuf::from("kept.rs")])
	);
}
