use std::ffi::OsStr;
use std::fs::{self, File, Metadata};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use once::ContentHash;
use tempfile::TempDir;

use crate::StampTable;
use crate::file_system::{FileSystem, FileSystemLook};

const DAY: Duration = Duration::from_hours(24);
const DAY_IN_MILLISECOND: u64 = 86_400_000;

struct Shelf {
	folder: TempDir,
	later: SystemTime,
}

impl Shelf {
	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let made = fs::metadata(folder.path()).unwrap().modified().unwrap();
		Self {
			folder,
			later: made.checked_add(DAY).unwrap(),
		}
	}

	fn table(&self, later: Duration) -> StampTable {
		let now = self.later.checked_add(later).unwrap();
		StampTable::open_with(self.table_file(), now, |_| FileSystem::OnDisk)
	}

	fn table_file(&self) -> PathBuf {
		self.folder.path().join("deep/stamp")
	}

	fn write(&self, name: &OsStr, text: &str) -> (PathBuf, Metadata) {
		let path = self.folder.path().join(name);
		fs::write(&path, text).unwrap();
		let metadata = fs::metadata(&path).unwrap();
		(path, metadata)
	}
}

fn hash(text: &str) -> String {
	ContentHash::of(text.as_bytes()).to_string()
}

fn is_known(table: &StampTable, path: &Path, metadata: &Metadata) -> bool {
	table.content(path, metadata).is_ok()
}

#[test]
fn known_content_is_not_read_again() {
	let shelf = Shelf::new();
	let (path, metadata) = shelf.write("a".as_ref(), "1");
	let table = shelf.table(Duration::ZERO);
	assert_eq!(table.content(&path, &metadata).unwrap(), hash("1"));
	fs::remove_file(&path).unwrap();
	assert_eq!(table.content(&path, &metadata).unwrap(), hash("1"));
	assert!(!is_known(&shelf.table(Duration::ZERO), &path, &metadata));

	table.keep().unwrap();
	let again = shelf.table(Duration::ZERO);
	assert_eq!(again.content(&path, &metadata).unwrap(), hash("1"));
	let (_, other) = shelf.write("a".as_ref(), "2");
	assert_eq!(again.content(&path, &other).unwrap(), hash("2"));
}

#[test]
fn content_a_mapped_write_could_change_is_not_remembered() {
	let shelf = Shelf::new();
	let (path, metadata) = shelf.write("a".as_ref(), "1");
	let made = metadata.modified().unwrap();
	let on_disk: FileSystemLook = |_| FileSystem::OnDisk;
	for (age, look, is_remembered) in [
		(0, on_disk, false),
		(1_100, on_disk, false),
		(180_000, on_disk, false),
		(181_200, on_disk, true),
		(DAY_IN_MILLISECOND, |_| FileSystem::InMemory, false),
		(DAY_IN_MILLISECOND, |_| FileSystem::Unknown, false),
	] {
		fs::write(&path, "1").unwrap();
		let fresh = fs::metadata(&path).unwrap();
		let start = fresh.modified().unwrap().max(made);
		let now = start.checked_add(Duration::from_millis(age)).unwrap();
		let table = StampTable::open_with(shelf.table_file(), now, look);
		assert_eq!(table.content(&path, &fresh).unwrap(), hash("1"));
		fs::remove_file(&path).unwrap();
		assert_eq!(is_known(&table, &path, &fresh), is_remembered, "{age}");
	}
}

#[test]
fn content_of_another_file_than_the_one_looked_at_is_not_remembered() {
	let shelf = Shelf::new();
	let (path, metadata) = shelf.write("a".as_ref(), "1");
	drop(shelf.write("b".as_ref(), "2"));
	fs::rename(shelf.folder.path().join("b"), &path).unwrap();
	let table = shelf.table(Duration::ZERO);
	assert_eq!(table.content(&path, &metadata).unwrap(), hash("2"));
	fs::remove_file(&path).unwrap();
	assert!(!is_known(&table, &path, &metadata));
}

#[test]
fn broken_table_is_an_empty_one() {
	let shelf = Shelf::new();
	let (path, metadata) = shelf.write("a".as_ref(), "1");
	let (other, _) = shelf.write("ab".as_ref(), "2");
	let table = shelf.table(Duration::ZERO);
	for one in [&path, &other] {
		drop(table.content(one, &fs::metadata(one).unwrap()).unwrap());
	}
	table.keep().unwrap();
	fs::remove_file(&path).unwrap();
	let whole = fs::read(shelf.table_file()).unwrap();
	assert!(is_known(&shelf.table(Duration::ZERO), &path, &metadata));
	let cut_list = (0..whole.len()).map(|length| whole[..length].to_vec());
	let turned_list = (0..whole.len()).map(|at| {
		let mut turned = whole.clone();
		turned[at] ^= 1;
		turned
	});
	for broken in cut_list.chain(turned_list) {
		fs::write(shelf.table_file(), &broken).unwrap();
		assert!(!is_known(&shelf.table(Duration::ZERO), &path, &metadata));
	}
}

#[test]
fn table_is_written_only_when_something_was_learned() {
	let shelf = Shelf::new();
	let known_list = ["a", "b"].map(|name| shelf.write(name.as_ref(), "1"));
	let table = shelf.table(Duration::ZERO);
	let inode = || {
		fs::metadata(shelf.table_file())
			.ok()
			.map(|found| found.ino())
	};
	table.keep().unwrap();
	assert_eq!(inode(), None);
	for (path, metadata) in &known_list {
		assert!(is_known(&table, path, metadata));
		table.keep().unwrap();
		let written = File::open(shelf.table_file()).unwrap();
		assert!(is_known(&table, path, metadata));
		table.keep().unwrap();
		assert_eq!(inode(), Some(written.metadata().unwrap().ino()));
	}
	for (path, metadata) in &known_list {
		fs::remove_file(path).unwrap();
		assert!(is_known(&shelf.table(Duration::ZERO), path, metadata));
	}
}

#[test]
fn name_of_any_byte_is_kept() {
	let shelf = Shelf::new();
	let name_list: [&[u8]; 4] = [b"a\nb", b"a\xff", b"a\xff\xfe", b"\xc3"];
	let table = shelf.table(Duration::ZERO);
	let known_list = name_list.map(|name| shelf.write(OsStr::from_bytes(name), "1"));
	for (path, metadata) in &known_list {
		drop(table.content(path, metadata).unwrap());
	}
	table.keep().unwrap();
	let again = shelf.table(Duration::ZERO);
	for (path, metadata) in &known_list {
		fs::remove_file(path).unwrap();
		assert!(is_known(&again, path, metadata), "{path:?}");
	}
}

#[test]
fn content_nobody_asked_for_in_30_days_falls_out() {
	let shelf = Shelf::new();
	let (path, metadata) = shelf.write("a".as_ref(), "1");
	let (used, used_metadata) = shelf.write("b".as_ref(), "1");
	let table = shelf.table(Duration::ZERO);
	assert!(is_known(&table, &path, &metadata));
	assert!(is_known(&table, &used, &used_metadata));
	table.keep().unwrap();
	for day in [20_u32, 40] {
		let later = shelf.table(DAY * day);
		assert!(is_known(&later, &used, &used_metadata));
		later.keep().unwrap();
	}
	fs::remove_file(&path).unwrap();
	fs::remove_file(&used).unwrap();
	let last = shelf.table(DAY * 40);
	assert!(is_known(&last, &used, &used_metadata));
	assert!(!is_known(&last, &path, &metadata));
}

#[test]
fn tables_written_at_once_leave_1_whole_table() {
	let shelf = Shelf::new();
	let written = shelf.write("a".as_ref(), "1");
	let (path, metadata) = (&written.0, &written.1);
	thread::scope(|scope| {
		for _ in 0..4_u32 {
			let table = shelf.table(Duration::ZERO);
			let _writer = scope.spawn(move || {
				drop(table.content(path, metadata).unwrap());
				table.keep().unwrap();
			});
		}
	});
	fs::remove_file(path).unwrap();
	assert!(is_known(&shelf.table(Duration::ZERO), path, metadata));
	let name_count = fs::read_dir(shelf.table_file().parent().unwrap())
		.unwrap()
		.count();
	assert_eq!(name_count, 1);
}

#[test]
fn table_without_a_file_or_a_place_to_write_still_answers() {
	let shelf = Shelf::new();
	let (path, metadata) = shelf.write("a".as_ref(), "1");
	let table = StampTable::default();
	assert_eq!(table.content(&path, &metadata).unwrap(), hash("1"));
	table.keep().unwrap();
	let blocked = StampTable::open_with(path.join("stamp"), shelf.later, |_| FileSystem::OnDisk);
	assert_eq!(blocked.content(&path, &metadata).unwrap(), hash("1"));
	for _ in 0..2_u32 {
		drop(blocked.keep().unwrap_err());
	}
}
