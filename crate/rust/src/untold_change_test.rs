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

fn edited_beside(is_documentation: bool, file_list: &[(&str, &str)], edited: &str) -> Staleness {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	for (name, content) in file_list {
		let path = root.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}
	let mut input_map: InputMap = file_list
		.iter()
		.filter(|(name, _)| !name.starts_with("target"))
		.map(|(name, _)| (PathBuf::from(name), id("before")))
		.collect();
	let guard = StaleGuard::new(&root.join("target")).with_documentation(is_documentation);
	guard.keep(&input_map, SystemTime::UNIX_EPOCH).unwrap();
	let _: Option<ObjectId> = input_map.insert(edited.into(), id("after"));
	guard.staleness(&input_map, root).unwrap()
}

#[test]
fn package_with_a_script_is_stale_once_a_file_it_did_not_declare_changes() {
	let file_list = [
		("Cargo.toml", ""),
		("one/Cargo.toml", "[package]\nname = \"one\"\n"),
		("one/build.rs", ""),
		("one/told.txt", ""),
		("two/Cargo.toml", "[package]\nname = \"two\"\n"),
		("two/src/lib.rs", ""),
		("two/x.proto", ""),
		(
			"target/debug/build/one/0123456789abcdef/run/stdout",
			"cargo::rerun-if-changed=build.rs\ncargo::rerun-if-changed=told.txt\n",
		),
		(
			"target/debug/build/two/0123456789abcdef/out/two.d",
			"two/src/lib.rs:\ntwo/x.proto:\n",
		),
	];
	assert_eq!(
		edited_beside(false, &file_list, "two/x.proto"),
		package("one")
	);
	assert_eq!(
		edited_beside(false, &file_list, "one/told.txt"),
		Staleness::Fresh
	);
	assert_eq!(
		edited_beside(false, &file_list, "two/src/lib.rs"),
		Staleness::Fresh
	);
}

#[test]
fn documentation_that_includes_a_file_of_another_folder_is_stale() {
	let with_source = |source| {
		[
			("Cargo.toml", ""),
			("one/Cargo.toml", ""),
			("one/src/lib.rs", source),
			("doc/en.md", ""),
			(
				"target/debug/build/one/0123456789abcdef/out/one.d",
				"doc/en.md:\n",
			),
		]
	};
	let named = with_source("#![doc = include_str!(\"../../doc/en.md\")]");
	assert_eq!(edited_beside(true, &named, "doc/en.md"), package("one"));
	assert_eq!(edited_beside(false, &named, "doc/en.md"), Staleness::Fresh);
	let hidden = with_source("#![doc = include_str!($page)]");
	assert_eq!(edited_beside(true, &hidden, "doc/en.md"), package("one"));
	let plain = with_source("pub fn plain() {}");
	assert_eq!(edited_beside(true, &plain, "doc/en.md"), Staleness::Fresh);
}
