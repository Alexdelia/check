use std::collections::BTreeSet;
use std::path::Path;

use crate::{CacheFolder, RepositoryFolder};

fn folder() -> RepositoryFolder {
	CacheFolder::new("/cache".into()).repository(Path::new("/gone"))
}

#[test]
fn every_part_has_its_own_place() {
	let folder = folder();

	assert_eq!(folder.shell(), folder.root().join("shell"));
	assert_eq!(folder.snapshot(), folder.root().join("snapshot"));
	assert_eq!(folder.temporary(), folder.root().join("temporary"));
	assert_eq!(folder.lane("gpu-1"), folder.root().join("lane/gpu-1.lock"));
}

#[test]
fn any_lane_name_is_one_file_of_its_own() {
	let long = "a".repeat(300);
	let name_list = [
		"", ".", "..", "a/b", "../../x", "a b", "a\0b", "\u{e9}", ".a", &long,
	];
	let path_set: BTreeSet<_> = name_list.iter().map(|name| folder().lane(name)).collect();

	assert_eq!(path_set.len(), name_list.len());
	for path in path_set {
		assert_eq!(path.parent(), Some(folder().root().join("lane").as_path()));
		assert!(path.file_name().unwrap().len() < 200);
		assert!(!path.to_str().unwrap().contains('\0'));
	}
}
