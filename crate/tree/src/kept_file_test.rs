use std::fs::{self, File};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::{KeptReader, KeptWriter};

const FORMAT: &str = "test 1";
const NUMBER_LIST: [u64; 6] = [0, 1, 127, 128, 0x1234_5678_9abc, u64::MAX];

fn writer() -> KeptWriter {
	let mut writer = KeptWriter::new(FORMAT);
	writer.push_count(NUMBER_LIST.len());
	for number in NUMBER_LIST {
		writer.push_number(number);
		writer.push_digest(number);
	}
	writer.push_bytes(b"\xff\0name");
	writer
}

#[test]
fn what_was_kept_is_read() {
	let folder = TempDir::new().unwrap();
	let place = folder.path().join("new/kept");
	writer().keep(&place).unwrap();
	let mut reader = KeptReader::open(&place, FORMAT).unwrap();
	let pair_list = reader
		.list(|item| Some((item.number()?, item.digest()?)))
		.unwrap();
	assert_eq!(pair_list, NUMBER_LIST.map(|number| (number, number)));
	assert_eq!(reader.bytes().unwrap(), b"\xff\0name");
	assert_eq!(reader.number(), None);
	assert_eq!(fs::read_dir(place.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn broken_cut_absent_or_foreign_file_is_not_read() {
	let folder = TempDir::new().unwrap();
	let place = folder.path().join("kept");
	assert!(KeptReader::open(&place, FORMAT).is_none());
	writer().keep(&place).unwrap();
	assert!(KeptReader::open(&place, "test 2").is_none());
	let whole = fs::read(&place).unwrap();
	for position in 0..whole.len() {
		let mut broken = whole.clone();
		broken[position] ^= 0x10;
		fs::write(&place, broken).unwrap();
		assert!(KeptReader::open(&place, FORMAT).is_none(), "{position}");
		fs::write(&place, &whole[..position]).unwrap();
		assert!(KeptReader::open(&place, FORMAT).is_none(), "{position}");
	}
}

#[test]
fn only_the_newest_files_of_a_folder_stay() {
	let folder = tempfile::tempdir().unwrap();
	for number in 0..5_u64 {
		let place = folder.path().join(number.to_string());
		KeptWriter::new("a").keep_among(&place, 3).unwrap();
		let changed = SystemTime::UNIX_EPOCH + Duration::from_secs(number);
		File::options()
			.write(true)
			.open(&place)
			.unwrap()
			.set_modified(changed)
			.unwrap();
	}
	KeptWriter::new("a")
		.keep_among(&folder.path().join("last"), 3)
		.unwrap();
	let mut name_list: Vec<_> = fs::read_dir(folder.path())
		.unwrap()
		.map(|entry| entry.unwrap().file_name())
		.collect();
	name_list.sort_unstable();
	assert_eq!(name_list, ["3", "4", "last"]);
}
