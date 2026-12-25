use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;
use tree::{ObjectFormat, ObjectId};

use crate::{StaleGuard, Staleness};

const HOUR: Duration = Duration::from_secs(3600);

struct Place {
	folder: TempDir,
	started: SystemTime,
}

impl Place {
	fn guard(&self) -> StaleGuard {
		StaleGuard::new(&self.folder.path().join("target"))
	}

	fn input_map(&self) -> BTreeMap<PathBuf, ObjectId> {
		fs::read_dir(self.root())
			.unwrap()
			.map(|entry| {
				let path = entry.unwrap().path();
				let content = fs::read(&path).unwrap_or_default();
				(
					path.file_name().unwrap().into(),
					ObjectId::of_blob(ObjectFormat::Sha1, &content),
				)
			})
			.collect()
	}

	fn is_stale(&self) -> bool {
		self.staleness() != Staleness::Fresh
	}

	fn keep(&self) {
		self.guard().keep(&self.input_map(), self.started).unwrap();
	}

	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		fs::create_dir_all(folder.path().join("target/debug")).unwrap();
		fs::create_dir_all(folder.path().join("root")).unwrap();
		let place = Self {
			folder,
			started: at(1000),
		};
		place.write("a.rs", "one", at(999));
		place
	}

	fn root(&self) -> PathBuf {
		self.folder.path().join("root")
	}

	fn staleness(&self) -> Staleness {
		self.guard()
			.staleness(&self.input_map(), &self.root())
			.unwrap()
	}

	fn write(&self, name: &str, content: &str, modified: SystemTime) {
		let path = self.root().join(name);
		fs::write(&path, content).unwrap();
		File::options()
			.write(true)
			.open(path)
			.unwrap()
			.set_modified(modified)
			.unwrap();
	}
}

fn at(hour: u32) -> SystemTime {
	SystemTime::UNIX_EPOCH
		.checked_add(HOUR.checked_mul(hour).unwrap())
		.unwrap()
}

#[test]
fn target_without_a_past_is_never_stale_when_empty_and_always_when_filled() {
	let place = Place::new();
	assert!(place.is_stale());
	fs::remove_dir(place.folder.path().join("target/debug")).unwrap();
	assert!(!place.is_stale());
	fs::remove_dir(place.folder.path().join("target")).unwrap();
	assert!(!place.is_stale());
}

#[test]
fn unreadable_past_is_stale() {
	let place = Place::new();
	place.keep();
	assert!(!place.is_stale());
	fs::write(place.folder.path().join("target.input.json"), "{").unwrap();
	assert!(place.is_stale());
}

#[test]
fn other_build_setting_is_stale() {
	let place = Place::new();
	place.keep();
	let staleness = |setting: &str| {
		place
			.guard()
			.with_setting(setting)
			.staleness(&place.input_map(), &place.root())
			.unwrap()
	};
	assert_eq!(staleness("coverage"), Staleness::Workspace);
	assert_eq!(staleness(""), Staleness::Fresh);
}

#[test]
fn other_environment_makes_everything_stale() {
	let place = Place::new();
	place.keep();
	let guard = place.guard().with_environment("other");
	assert_eq!(
		guard.staleness(&place.input_map(), &place.root()).unwrap(),
		Staleness::Target
	);
	assert!(!guard.shares_environment(&place.folder.path().join("target")));
	assert!(
		place
			.guard()
			.shares_environment(&place.folder.path().join("target"))
	);
}

#[test]
fn other_content_is_stale_only_when_its_time_hides_it_from_cargo() {
	let place = Place::new();
	place.keep();
	place.write("a.rs", "two", at(1001));
	assert!(!place.is_stale());
	place.write("a.rs", "two", place.started);
	assert!(place.is_stale());
	place.write("a.rs", "one", at(999));
	assert!(!place.is_stale());
}

#[test]
fn new_file_with_an_old_time_is_stale() {
	let place = Place::new();
	place.keep();
	place.write("b.rs", "new", at(999));
	assert!(place.is_stale());
}

#[test]
fn second_file_of_a_module_is_stale_since_cargo_does_not_look_for_it() {
	for (known, new, expected) in [
		("src/one.rs", "src/one/mod.rs", true),
		("src/one/mod.rs", "src/one.rs", true),
		("src/one.rs", "src/two/mod.rs", false),
		("src/one.rs", "src/one/part.rs", false),
	] {
		let place = Place::new();
		let id = ObjectId::of_blob(ObjectFormat::Sha1, b"x");
		let mut input_map = BTreeMap::from([(PathBuf::from(known), id)]);
		place.guard().keep(&input_map, place.started).unwrap();
		let _: Option<ObjectId> = input_map.insert(new.into(), id);
		assert_eq!(
			place.guard().staleness(&input_map, &place.root()).unwrap() != Staleness::Fresh,
			expected,
			"{known} {new}"
		);
	}
}

#[test]
fn new_link_to_an_old_file_is_stale() {
	let place = Place::new();
	place.keep();
	symlink("a.rs", place.root().join("link.rs")).unwrap();
	assert!(place.is_stale());
}

#[test]
fn input_missing_on_disk_is_left_to_cargo() {
	let place = Place::new();
	place.keep();
	let mut input_map = place.input_map();
	let id = ObjectId::of_blob(ObjectFormat::Sha1, b"gone");
	let _: Option<ObjectId> = input_map.insert("a.rs/inside".into(), id);
	let _: Option<ObjectId> = input_map.insert("gone.rs".into(), id);
	assert_eq!(
		place.guard().staleness(&input_map, &place.root()).unwrap(),
		Staleness::Fresh
	);
}

#[test]
fn deleted_file_is_stale_only_beside_a_build_script_that_names_no_input() {
	for (script, expected) in [
		(None, false),
		(Some("println!(\"cargo::rerun-if-changed=x\");"), false),
		(Some("list_files();"), true),
	] {
		let place = Place::new();
		if let Some(content) = script {
			place.write("build.rs", content, at(999));
		}
		place.keep();
		fs::remove_file(place.root().join("a.rs")).unwrap();
		assert_eq!(place.is_stale(), expected, "{script:?}");
	}
}

#[test]
fn file_changed_after_the_start_is_forgotten() {
	let place = Place::new();
	place.guard().settle(&place.root()).unwrap();
	place.keep();
	place.guard().settle(&place.root()).unwrap();
	assert!(place.is_stale());
	let now = fs::metadata(place.root()).unwrap().modified().unwrap();
	let later = now.checked_add(HOUR).unwrap();
	place.guard().keep(&place.input_map(), later).unwrap();
	place.guard().settle(&place.root()).unwrap();
	assert!(!place.is_stale());
}

#[test]
fn past_that_cannot_be_written_is_an_error() {
	let place = Place::new();
	let blocked = StaleGuard::new(&place.root().join("a.rs/target"));
	assert!(blocked.keep(&BTreeMap::new(), place.started).is_err());
	assert_eq!(
		blocked
			.staleness(&BTreeMap::new(), Path::new("/"))
			.unwrap_err()
			.kind(),
		ErrorKind::NotADirectory
	);
}
