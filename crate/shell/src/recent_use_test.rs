use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use tempfile::NamedTempFile;

use crate::recent_use::note_use;

fn at(second: u64) -> SystemTime {
	SystemTime::UNIX_EPOCH
		.checked_add(Duration::from_secs(second))
		.unwrap()
}

fn used_after(file: &NamedTempFile, second: u64) -> SystemTime {
	note_use(file.path(), at(second));
	fs::metadata(file.path()).unwrap().modified().unwrap()
}

#[test]
fn use_is_noted_once_an_hour() {
	let file = NamedTempFile::new().unwrap();
	file.as_file().set_modified(at(10)).unwrap();
	assert_eq!(used_after(&file, 3610), at(10));
	assert_eq!(used_after(&file, 3611), at(3611));
}

#[test]
fn date_in_the_future_is_corrected() {
	let file = NamedTempFile::new().unwrap();
	file.as_file().set_modified(at(90_000)).unwrap();
	assert_eq!(used_after(&file, 10), at(10));
}

#[test]
fn file_removed_meanwhile_is_no_problem() {
	let path = Path::new("/nowhere/key.json");
	note_use(path, at(10));
	assert!(!path.exists());
}
