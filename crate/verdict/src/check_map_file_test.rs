use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::thread;

use once::{Key, KeyEncoder};
use tempfile::TempDir;

use crate::{LastEnd, LastOutcome, LastRun, Told};

fn end(name: &str) -> LastEnd {
	LastEnd {
		failed_list: vec![name.to_owned()],
		outcome: LastOutcome::Failed,
		took_ms: 7,
		written_set: BTreeSet::from([PathBuf::from("gen.py")]),
	}
}

fn key(name: &str) -> Key {
	KeyEncoder::new(name, 1).key()
}

#[test]
fn each_check_is_exchanged_alone() {
	let folder = TempDir::new().unwrap();
	LastRun::keep(folder.path(), "a", end("first")).unwrap();
	LastRun::keep(folder.path(), "b", end("other")).unwrap();
	LastRun::keep(folder.path(), "a", end("second")).unwrap();

	let known = LastRun::read(folder.path());
	assert_eq!(known.check_map["a"], end("second"));
	assert_eq!(known.check_map["b"], end("other"));
}

#[test]
fn lost_or_broken_file_says_nothing_and_is_written_again() {
	for text in [
		"",
		"{",
		"[]",
		"{\"version\":2,\"check_map\":{\"a\":[]}}",
		"{\"version\":1}",
	] {
		let folder = TempDir::new().unwrap();
		fs::write(folder.path().join("told.json"), text).unwrap();
		assert_eq!(Told::read(folder.path()), Told::default(), "{text}");
		assert!(Told::read(folder.path()).is_new("a", &key("x")), "{text}");
		Told::keep(folder.path(), "a", BTreeSet::from([key("x")])).unwrap();
		assert!(!Told::read(folder.path()).is_new("a", &key("x")), "{text}");
	}
}

#[test]
fn told_is_exchanged_and_forgotten() {
	let folder = TempDir::new().unwrap();
	assert!(Told::read(folder.path()).is_new("a", &key("x")));
	Told::keep(folder.path(), "a", BTreeSet::from([key("x")])).unwrap();
	Told::keep(folder.path(), "a", BTreeSet::from([key("y")])).unwrap();
	let told = Told::read(folder.path());
	assert!(told.is_new("a", &key("x")));
	assert!(!told.is_new("a", &key("y")));
	assert!(told.is_new("b", &key("y")));
	Told::forget(folder.path(), "a").unwrap();

	assert!(Told::read(folder.path()).is_new("a", &key("y")));
}

#[test]
fn many_writers_lose_nothing() {
	let folder = TempDir::new().unwrap();
	let path = folder.path();
	thread::scope(|scope| {
		for number in 0_u32..16_u32 {
			let _writer = scope.spawn(move || {
				LastRun::keep(path, &format!("c{number}"), end("x")).unwrap();
			});
		}
	});

	assert_eq!(LastRun::read(path).check_map.len(), 16);
}
