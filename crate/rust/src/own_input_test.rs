use std::ffi::OsStr;
use std::path::PathBuf;

use once::Key;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::identity_with_input;
use crate::test_support::key;

fn identity(name: &str, content: &str) -> Key {
	let file = |path: &str, text: &str| {
		(
			PathBuf::from(path),
			Entry {
				id: ObjectId::of_blob(ObjectFormat::Sha1, text.as_bytes()),
				kind: EntryKind::File,
			},
		)
	};
	let tree = Tree::from_entry_list(vec![file("a.md", "same"), file(name, content)]);
	identity_with_input(&key("identity"), &tree, &|path| {
		path.extension() == Some(OsStr::new("toml"))
	})
}

#[test]
fn chosen_files_change_the_identity_by_name_and_content() {
	let before = identity("a.toml", "1");
	assert_eq!(before, identity("a.toml", "1"));
	assert_ne!(before, identity("a.toml", "2"));
	assert_ne!(before, identity("b.toml", "1"));
}

#[test]
fn other_files_do_not_change_the_identity() {
	assert_eq!(identity("b.md", "1"), identity("b.md", "2"));
}
