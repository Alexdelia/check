use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::stale_bytecode::remove_stale_bytecode;
use crate::stale_type_cache::empty_stale_type_cache;
use crate::write_time::change_time;

fn project() -> (TempDir, Vec<PathBuf>) {
	let folder = TempDir::new().unwrap();
	for name in [
		"__pycache__/a.cpython-313.pyc",
		"__pycache__/other.cpython-313.pyc",
		".mypy_cache/3.13/cache.db",
		".mypy_cache/CACHEDIR.TAG",
		"a.py",
	] {
		let path = folder.path().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, "1").unwrap();
	}
	let source_list = vec![folder.path().join("a.py")];
	(folder, source_list)
}

fn set_time(path: &Path, since_epoch: Duration) {
	File::options()
		.write(true)
		.open(path)
		.unwrap()
		.set_modified(SystemTime::UNIX_EPOCH.checked_add(since_epoch).unwrap())
		.unwrap();
}

fn keeps_the_type_cache(folder: &Path, since_change: i64) -> bool {
	let source = folder.join("a.py");
	set_time(
		&source,
		Duration::from_secs(change_time(&source).unwrap().as_secs()),
	);
	let changed = change_time(&source).unwrap();
	let distance = Duration::from_nanos(since_change.unsigned_abs());
	let moment = if since_change < 0 {
		changed.checked_sub(distance)
	} else {
		changed.checked_add(distance)
	}
	.unwrap();
	for name in ["3.13/cache.db", "CACHEDIR.TAG"] {
		set_time(&folder.join(".mypy_cache").join(name), moment);
	}
	empty_stale_type_cache(&[source], folder);
	folder.join(".mypy_cache/3.13/cache.db").exists()
}

#[test]
fn bytecode_that_is_not_surely_younger_than_its_source_goes() {
	let (folder, source_list) = project();
	remove_stale_bytecode(&source_list);
	let left: Vec<PathBuf> = fs::read_dir(folder.path().join("__pycache__"))
		.unwrap()
		.map(|entry| entry.unwrap().path())
		.collect();
	assert_eq!(
		left,
		[folder.path().join("__pycache__/other.cpython-313.pyc")]
	);
}

#[test]
fn type_cache_written_in_the_second_of_an_edit_and_before_it_goes() {
	for (since_change, left) in [(-1, false), (1, true), (-2_000_000_000, true)] {
		let (folder, _) = project();
		assert_eq!(
			keeps_the_type_cache(folder.path(), since_change),
			left,
			"{since_change}"
		);
	}
}
