use std::fs;
use std::path::PathBuf;
use std::slice;

use tempfile::TempDir;

use crate::TestMemory as _;
use crate::file_stamp::FileStamp;
use crate::object_hash::ObjectHash;
use crate::object_hash_map::{MEMO_DOMAIN, object_hash_map};
use crate::test_support::{MemoryMap, broken_message, wait};

#[test]
fn every_file_is_hashed_and_a_known_file_is_not_read_again() {
	let folder = TempDir::new().unwrap();
	let path_list: Vec<PathBuf> = (0..40_u8)
		.map(|number| {
			let path = folder.path().join(format!("binary-{number}"));
			fs::write(&path, number.to_string()).unwrap();
			path
		})
		.collect();
	let memory = MemoryMap::new();
	let first = wait(object_hash_map(&path_list, &memory)).unwrap();
	assert_eq!(first.len(), 40);
	for path in &path_list {
		assert_eq!(first[path], ObjectHash::of_file(path).unwrap());
	}
	let metadata = fs::metadata(&path_list[0]).unwrap();
	let name = FileStamp::of(&metadata).memo_name(MEMO_DOMAIN, &path_list[0]);
	let planted = first[&path_list[1]];
	memory.set_memo(&name, &planted.to_memo()).unwrap();
	let second = wait(object_hash_map(&path_list, &memory)).unwrap();
	assert_eq!(second[&path_list[0]], planted);
}

#[test]
fn rewritten_file_is_hashed_again() {
	let folder = TempDir::new().unwrap();
	let path = folder.path().join("binary");
	let memory = MemoryMap::new();
	fs::write(&path, "one").unwrap();
	let before = wait(object_hash_map(slice::from_ref(&path), &memory)).unwrap();
	fs::write(folder.path().join("next"), "two").unwrap();
	fs::rename(folder.path().join("next"), &path).unwrap();
	let after = wait(object_hash_map(slice::from_ref(&path), &memory)).unwrap();
	assert_ne!(before[&path], after[&path]);
}

#[test]
fn missing_file_is_no_verdict() {
	let end = wait(object_hash_map(&["/no/binary".into()], &MemoryMap::new())).unwrap_err();
	assert!(broken_message(*end).starts_with("cannot read the test binary /no/binary: "));
}
