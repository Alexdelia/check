use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use tempfile::TempDir;
use tree::{ObjectFormat, ObjectId};

use crate::{StaleGuard, Staleness};

const FILE_LIST: [&str; 7] = [
	"Cargo.toml",
	"dx/tool.txt",
	"one/Cargo.toml",
	"one/data.txt",
	"one/named.txt",
	"one/src/lib.rs",
	"two/Cargo.toml",
];

type InputMap = BTreeMap<PathBuf, ObjectId>;

fn id(content: &str) -> ObjectId {
	ObjectId::of_blob(ObjectFormat::Sha1, content.as_bytes())
}

fn staleness(is_documentation: bool, change: impl FnOnce(&mut InputMap)) -> Staleness {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	let output = root.join("target/debug/build/one/0123456789abcdef/out");
	fs::create_dir_all(&output).unwrap();
	fs::write(
		output.join("one.d"),
		"one/src/lib.rs:\none/src/../named.txt:\n",
	)
	.unwrap();
	let mut input_map: InputMap = FILE_LIST
		.iter()
		.map(|name| (PathBuf::from(name), id("before")))
		.collect();
	for name in ["one/named.txt", "one/src/lib.rs"] {
		let path = root.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, "").unwrap();
	}
	let guard = StaleGuard::new(&root.join("target")).with_documentation(is_documentation);
	guard.keep(&input_map, SystemTime::UNIX_EPOCH).unwrap();
	change(&mut input_map);
	guard.staleness(&input_map, root).unwrap()
}

fn package(name: &str) -> Staleness {
	Staleness::Package([PathBuf::from(name)].into())
}

#[test]
fn package_of_a_file_cargo_never_heard_of_is_stale() {
	for name in ["one/data.txt", "one/new.sql"] {
		let edited = staleness(false, |input_map| {
			let _: Option<ObjectId> = input_map.insert(name.into(), id("after"));
		});
		assert_eq!(edited, package("one"), "{name}");
	}
	let deleted = staleness(false, |input_map| {
		let _: Option<ObjectId> = input_map.remove(&PathBuf::from("one/data.txt"));
	});
	assert_eq!(deleted, package("one"));
}

#[test]
fn file_cargo_follows_by_itself_is_left_to_it() {
	for name in [
		"Cargo.toml",
		"one/named.txt",
		"one/src/lib.rs",
		"one/src/new.rs",
	] {
		let edited = staleness(false, |input_map| {
			let _: Option<ObjectId> = input_map.insert(name.into(), id("after"));
		});
		assert_eq!(edited, Staleness::Fresh, "{name}");
	}
}

#[test]
fn file_no_nested_package_holds_belongs_to_the_nearest_one() {
	let edited = staleness(false, |input_map| {
		let _: Option<ObjectId> = input_map.insert("dx/tool.txt".into(), id("after"));
	});
	assert_eq!(edited, package(""));
}

#[test]
fn documentation_never_sees_a_deletion() {
	for name in ["one/named.txt", "one/src/lib.rs"] {
		let delete = |input_map: &mut InputMap| {
			let _: Option<ObjectId> = input_map.remove(&PathBuf::from(name));
		};
		assert_eq!(staleness(true, delete), Staleness::Workspace, "{name}");
		assert_eq!(staleness(false, delete), Staleness::Fresh, "{name}");
	}
}
