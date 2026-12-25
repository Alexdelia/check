use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use tempfile::TempDir;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::KeyedPlace;

struct Place {
	folder: TempDir,
	tree: Tree,
}

impl Place {
	fn new(entry_list: &[(&str, EntryKind)]) -> Self {
		let folder = TempDir::new().unwrap();
		fs::create_dir_all(folder.path().join("root")).unwrap();
		let id = ObjectId::of_blob(ObjectFormat::Sha1, b"x");
		let tree = Tree::from_entry_list(
			entry_list
				.iter()
				.map(|(name, kind)| (PathBuf::from(name), Entry { id, kind: *kind }))
				.collect(),
		);
		Self { folder, tree }
	}

	fn root(&self) -> PathBuf {
		self.folder.path().canonicalize().unwrap().join("root")
	}

	fn unkeyed(&self, name_list: &[&str]) -> Vec<PathBuf> {
		let compiled_set = name_list
			.iter()
			.map(|name| self.root().join(name))
			.collect();
		KeyedPlace {
			input: &|path| !path.starts_with("left"),
			outside_list: &[PathBuf::from("../package")],
			root: &self.root(),
			tree: &self.tree,
		}
		.unkeyed_input_list(&compiled_set)
	}

	fn write(&self, name: &str) {
		let path = self.root().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, "x").unwrap();
	}
}

#[test]
fn file_git_does_not_track_is_named() {
	let place = Place::new(&[
		("src/lib.rs", EntryKind::File),
		("sub", EntryKind::Submodule),
	]);
	for name in ["made.rs", "src/lib.rs", "sub/src/lib.rs"] {
		place.write(name);
	}
	assert_eq!(
		place.unkeyed(&["gone.rs", "made.rs", "src/lib.rs", "sub/src/lib.rs"]),
		[PathBuf::from("made.rs")]
	);
}

#[test]
fn folder_that_is_1_entry_is_known_when_the_check_takes_the_entry() {
	for kind in [EntryKind::Submodule, EntryKind::Symlink] {
		let place = Place::new(&[("left", kind), ("sub", kind)]);
		place.write("sub/src/lib.rs");
		place.write("left/src/lib.rs");
		assert_eq!(
			place.unkeyed(&["left/src/lib.rs", "sub/src/lib.rs"]),
			[PathBuf::from("left/src/lib.rs")]
		);
	}
}

#[test]
fn link_counts_as_the_file_it_leads_to() {
	let place = Place::new(&[
		("real.rs", EntryKind::File),
		("link.rs", EntryKind::Symlink),
	]);
	place.write("real.rs");
	place.write("made.rs");
	symlink("real.rs", place.root().join("link.rs")).unwrap();
	assert_eq!(place.unkeyed(&["link.rs"]), Vec::<PathBuf>::new());
	fs::remove_file(place.root().join("link.rs")).unwrap();
	symlink("made.rs", place.root().join("link.rs")).unwrap();
	assert_eq!(place.unkeyed(&["link.rs"]), [PathBuf::from("link.rs")]);
}

#[test]
fn file_outside_of_the_project_is_named_unless_it_never_changes() {
	let place = Place::new(&[]);
	place.write("../beside.rs");
	place.write("../registry/src/far/lib.rs");
	let beside = place.root().parent().unwrap().join("beside.rs");
	let immutable = place
		.root()
		.parent()
		.unwrap()
		.join("registry/src/far/lib.rs");
	let shown = [beside.to_str().unwrap(), immutable.to_str().unwrap()];
	assert_eq!(place.unkeyed(&shown), [beside.as_path()]);
}

#[test]
fn first_five_are_named_in_order() {
	let place = Place::new(&[]);
	let name_list = ["6", "5", "4", "3", "2", "1"];
	for name in name_list {
		place.write(name);
	}
	assert_eq!(
		place.unkeyed(&name_list),
		["1", "2", "3", "4", "5"].map(PathBuf::from)
	);
}

#[test]
fn file_that_the_check_does_not_take_is_named() {
	let place = Place::new(&[("left/a.txt", EntryKind::File), ("a.txt", EntryKind::File)]);
	place.write("left/a.txt");
	place.write("a.txt");
	assert_eq!(
		place.unkeyed(&["left/a.txt", "a.txt"]),
		[PathBuf::from("left/a.txt")]
	);
}

#[test]
fn source_of_a_package_outside_is_known_and_what_it_makes_is_not() {
	let place = Place::new(&[]);
	place.write("../package/src/lib.rs");
	place.write("../package/target/made.rs");
	let package = place.root().parent().unwrap().join("package");
	let shown = ["src/lib.rs", "target/made.rs"].map(|name| package.join(name));
	let name_list = shown.each_ref().map(|path| path.to_str().unwrap());
	assert_eq!(place.unkeyed(&name_list), [shown[1].as_path()]);
}
