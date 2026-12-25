use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use once::Key;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::disk_input::DiskInput;
use crate::file_stamp::FileStamp;
use crate::test_support::{Project, wait};
use crate::{TestMemory as _, TestRequest};

const LARGE: usize = 1 << 20;

fn id(content: &[u8]) -> ObjectId {
	ObjectId::of_blob(ObjectFormat::Sha1, content)
}

fn read(project: &Project, name: &str, kind: EntryKind) -> DiskInput {
	let entry = Entry {
		id: id(b"tree"),
		kind,
	};
	let tree = Tree::from_entry_list(vec![(PathBuf::from(name), entry)]);
	project.with_request(|request| {
		let with_tree = TestRequest {
			tree: &tree,
			..*request
		};
		wait(DiskInput::read(&with_tree, &project.memory))
	})
}

#[test]
fn content_on_disk_wins_over_the_tree() {
	let project = Project::new();
	project.write("a", "disk");
	symlink("a", project.path("link")).unwrap();
	for (name, kind, expected) in [
		("a", EntryKind::File, Some(id(b"disk"))),
		("a", EntryKind::Executable, Some(id(b"disk"))),
		("a", EntryKind::Submodule, Some(id(b"tree"))),
		("gone", EntryKind::File, None),
		("gone", EntryKind::Symlink, None),
		("link", EntryKind::Symlink, Some(id(b"a"))),
	] {
		let disk = read(&project, name, kind);
		assert_eq!(disk.id(Path::new(name)), expected, "{name} {kind:?}");
		assert_eq!(disk.id_map().len(), usize::from(expected.is_some()));
	}
}

#[test]
fn moved_file_is_noticed() {
	let project = Project::new();
	project.write("a", "disk");
	let disk = read(&project, "a", EntryKind::File);
	let path_list = ["a", "unknown"].map(PathBuf::from);
	assert_eq!(disk.moved(&project.root(), &path_list), None);
	project.write("a", "longer than before");
	assert_eq!(
		disk.moved(&project.root(), &path_list),
		Some(Path::new("a"))
	);
	fs::remove_file(project.path("a")).unwrap();
	assert_eq!(
		disk.moved(&project.root(), &path_list),
		Some(Path::new("a"))
	);
}

#[test]
fn large_file_is_read_once() {
	let project = Project::new();
	project.write("large", &"x".repeat(LARGE));
	let path = project.path("large");
	let memo_name = || -> Key {
		FileStamp::of_path(&path)
			.unwrap()
			.memo_name("check-rust-large-input", &path)
	};
	let first = read(&project, "large", EntryKind::File);
	assert_eq!(first.id(Path::new("large")), Some(id(&vec![b'x'; LARGE])));
	let known = id(b"known").to_string();
	project
		.memory
		.set_memo(&memo_name(), known.as_bytes())
		.unwrap();
	let again = read(&project, "large", EntryKind::File);
	assert_eq!(again.id(Path::new("large")), Some(id(b"known")));
	project.write("large", &"y".repeat(LARGE + 1));
	let changed = read(&project, "large", EntryKind::File);
	assert_eq!(
		changed.id(Path::new("large")),
		Some(id(&vec![b'y'; LARGE + 1]))
	);
}
