use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tempfile::TempDir;
use tree::Stamp;

use crate::copied_stamp::copied_stamp;

const MUCH_LATER: Duration = Duration::from_secs(1 << 32);

struct Pair {
	_folder: TempDir,
	copy: PathBuf,
	origin: PathBuf,
}

fn pair() -> Pair {
	let folder = TempDir::new().unwrap();
	let [copy, origin] = ["copy", "origin"].map(|name| folder.path().join(name));
	for place in [&copy, &origin] {
		fs::create_dir_all(place).unwrap();
		fs::write(place.join("a"), "1").unwrap();
	}
	Pair {
		_folder: folder,
		copy,
		origin,
	}
}

fn copied_at(pair: &Pair, moment: SystemTime) {
	File::options()
		.write(true)
		.open(pair.copy.join("a"))
		.unwrap()
		.set_modified(moment)
		.unwrap();
}

#[test]
fn file_changed_before_it_was_copied_has_the_stamp_of_its_origin() {
	let pair = pair();
	let origin = pair.origin.join("a");
	let found = || copied_stamp(&pair.copy.join("a"), &origin);
	copied_at(&pair, UNIX_EPOCH.checked_add(MUCH_LATER).unwrap());
	assert_eq!(found(), Some(Stamp::of(&fs::metadata(&origin).unwrap())));
	copied_at(&pair, UNIX_EPOCH);
	fs::write(&origin, "2").unwrap();
	assert_eq!(found(), None);
}

#[test]
fn folder_is_the_same_while_it_holds_the_same_names() {
	let pair = pair();
	let found = || copied_stamp(&pair.copy, &pair.origin);
	fs::write(pair.copy.join(".gitignore"), "*").unwrap();
	assert!(found().is_some());
	symlink("a", pair.origin.join("b")).unwrap();
	assert_eq!(found(), None);
}
