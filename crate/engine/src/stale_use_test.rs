use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;
use trace::{Access, Trace};
use tree::Stamp;

use crate::stale_use::removed_stale_use;
use crate::write_time::change_time;

const MARK: &str = "# This file is a cache directory tag automatically created by mypy.\n";

fn set_time(path: &Path, since_epoch: Duration) {
	File::options()
		.write(true)
		.open(path)
		.unwrap()
		.set_modified(SystemTime::UNIX_EPOCH.checked_add(since_epoch).unwrap())
		.unwrap();
}

fn trace_of(path_list: &[&PathBuf]) -> Trace {
	Trace {
		access_map: path_list
			.iter()
			.map(|path| ((*path).clone(), Access::Read))
			.collect(),
		first_seen_map: path_list
			.iter()
			.map(|path| ((*path).clone(), Stamp::of(&fs::metadata(path).unwrap())))
			.collect(),
		..Trace::default()
	}
}

fn written_after(path: &Path, earlier: &Path) {
	while change_time(path) <= change_time(earlier) {
		fs::write(path, "1").unwrap();
	}
}

#[test]
fn bytecode_older_than_its_source_goes_after_the_run() {
	let folder = TempDir::new().unwrap();
	let source = folder.path().join("a.py");
	let bytecode = folder.path().join("__pycache__/a.cpython-313.pyc");
	fs::create_dir_all(bytecode.parent().unwrap()).unwrap();
	let stale = || removed_stale_use(&trace_of(&[&source, &bytecode])).len();

	fs::write(&source, "1").unwrap();
	written_after(&bytecode, &source);
	assert_eq!(stale(), 0);

	written_after(&source, &bytecode);
	let mut own = trace_of(&[&source, &bytecode]);
	own.written_set = [bytecode.clone()].into();
	assert_eq!(removed_stale_use(&own).len(), 0);

	fs::hard_link(&source, folder.path().join("linked.py")).unwrap();
	assert_eq!(stale(), 0);
	fs::remove_file(folder.path().join("linked.py")).unwrap();

	set_time(&bytecode, Duration::from_secs(1));
	written_after(&source, &bytecode);
	assert_eq!(stale(), 0);

	fs::remove_file(&bytecode).unwrap();
	fs::write(&bytecode, "1").unwrap();
	written_after(&source, &bytecode);
	assert_eq!(stale(), 1);
	assert!(!bytecode.exists());
}

#[test]
fn type_cache_in_a_folder_of_its_own_goes_after_the_run() {
	for (since_change, count) in [(-1_i8, 1), (1_i8, 0)] {
		let folder = TempDir::new().unwrap();
		let source = folder.path().join("a.py");
		let cache = folder.path().join("own/mypy");
		let database = cache.join("3.13/cache.db");
		fs::create_dir_all(database.parent().unwrap()).unwrap();
		fs::write(cache.join("CACHEDIR.TAG"), MARK).unwrap();
		for path in [&source, &database] {
			fs::write(path, "1").unwrap();
		}
		let second = change_time(&source).unwrap().as_secs();
		set_time(&source, Duration::from_secs(second));
		let changed = change_time(&source).unwrap();
		let moment = if since_change < 0_i8 {
			changed.checked_sub(Duration::from_nanos(1))
		} else {
			changed.checked_add(Duration::from_nanos(1))
		};
		set_time(&database, moment.unwrap());

		let stale_set = removed_stale_use(&trace_of(&[&source, &database]));
		assert_eq!(stale_set.len(), count, "{since_change}");
		assert_eq!(database.exists(), count == 0, "{since_change}");
	}
}

#[test]
fn what_lies_beside_the_type_cache_stays_and_makes_no_cache_old() {
	let folder = TempDir::new().unwrap();
	let source = folder.path().join("a.py");
	let path = |name: &str| folder.path().join("shared").join(name);
	let other_list = [
		"token",
		"ruff/big",
		"3.12/wheel",
		"3.13/wheel",
		"3.13/a/b.txt",
	];
	let memory_list = ["3.13/cache.0.db", "3.13/a/b.meta.json"];
	for name in other_list.iter().chain(&memory_list) {
		fs::create_dir_all(path(name).parent().unwrap()).unwrap();
		fs::write(path(name), "1").unwrap();
	}
	fs::write(path("CACHEDIR.TAG"), MARK).unwrap();
	fs::write(&source, "1").unwrap();
	let second = change_time(&source).unwrap().as_secs();
	set_time(&source, Duration::from_secs(second));
	let changed = change_time(&source).unwrap();
	let old = changed.checked_sub(Duration::from_nanos(1)).unwrap();
	let [database, token] = ["3.13/cache.0.db", "token"].map(path);

	set_time(&database, Duration::from_secs(1));
	set_time(&token, old);
	assert_eq!(
		removed_stale_use(&trace_of(&[&source, &database, &token])).len(),
		0
	);
	set_time(&database, old);
	assert_eq!(removed_stale_use(&trace_of(&[&source, &database])).len(), 1);
	for name in other_list {
		assert!(path(name).exists(), "{name}");
	}
	for name in memory_list {
		assert!(!path(name).exists(), "{name}");
	}
}
