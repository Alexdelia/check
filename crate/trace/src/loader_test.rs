use std::fs::{self, File};

use tempfile::TempDir;

use crate::loader::loader;

const PATH_AT: u64 = 176;

fn found(byte_list: &[u8]) -> Option<String> {
	let folder = TempDir::new().unwrap();
	let path = folder.path().join("program");
	fs::write(&path, byte_list).unwrap();
	loader(&File::open(&path).unwrap())
		.unwrap()
		.map(|name| name.display().to_string())
}

fn header(segment_count: u16) -> Vec<u8> {
	let mut text = b"\x7fELF\x02\x01".to_vec();
	text.resize(32, 0);
	text.extend(64_u64.to_le_bytes());
	text.resize(54, 0);
	text.extend(56_u16.to_le_bytes());
	text.extend(segment_count.to_le_bytes());
	text.resize(64, 0);
	text
}

fn segment(kind: u32, length: u64) -> Vec<u8> {
	let mut text = kind.to_le_bytes().to_vec();
	text.resize(8, 0);
	text.extend(PATH_AT.to_le_bytes());
	text.resize(32, 0);
	text.extend(length.to_le_bytes());
	text.resize(56, 0);
	text
}

#[test]
fn loader_is_named_by_its_segment() {
	let program = [
		header(2),
		segment(1, 1),
		segment(3, 14),
		b"/lib64/loader\0rest".to_vec(),
	]
	.concat();
	assert_eq!(found(&program).as_deref(), Some("/lib64/loader"));
}

#[test]
fn program_without_a_loader_has_none() {
	assert_eq!(found(&[header(1), segment(1, 1)].concat()), None);
	assert_eq!(found(&[header(1), segment(3, 9)].concat()), None);
	assert_eq!(found(&header(9)), None);
	assert_eq!(found(b"\x7fELF"), None);
	assert_eq!(found(b"plain text"), None);
	assert_eq!(found(b""), None);
}
