use std::cell::RefCell;
use std::fs;
use std::future::ready;
use std::io;
use std::path::{Path, PathBuf};

use capture::LocalFuture;
use futures::executor::block_on;
use once::{Key, KeyEncoder};
use rust::TestMemory;
use tempfile::TempDir;
use tree::{Tree, plain_tree};

use crate::guarded_memory::GuardedMemory;
use crate::own_input::OwnInput;
use crate::test_support::check_of;

const SETTING: &str = "[check.test]\npreset = \"test\"\ninput = [\"other/*\", \"!other/note\"]\n";

#[derive(Debug, Default)]
struct ListMemory(RefCell<Vec<&'static str>>);

impl TestMemory for ListMemory {
	fn memo(&self, _name: &Key) -> Option<Vec<u8>> {
		Some(b"memo".to_vec())
	}

	fn obstacle(&self) -> LocalFuture<'_, Option<String>> {
		Box::pin(ready(Some("obstacle".to_owned())))
	}

	fn passed(&self, _key: &Key) -> bool {
		true
	}

	fn profile(&self, _key: &Key) -> Option<PathBuf> {
		Some(PathBuf::from("profile"))
	}

	fn record(&self, _key: &Key, _profile: Option<&Path>) -> io::Result<()> {
		self.0.borrow_mut().push("record");
		Ok(())
	}

	fn set_memo(&self, _name: &Key, _value: &[u8]) -> io::Result<()> {
		self.0.borrow_mut().push("memo");
		Ok(())
	}
}

fn identity(root: &Path, tree: &Tree) -> Key {
	own_input(root, tree).identity(&key())
}

fn key() -> Key {
	KeyEncoder::new("identity", 1).key()
}

fn own_input(root: &Path, tree: &Tree) -> OwnInput {
	block_on(OwnInput::read(&check_of(SETTING), root, tree)).unwrap()
}

fn project() -> (TempDir, Tree) {
	let folder = TempDir::new().unwrap();
	fs::create_dir_all(folder.path().join("other")).unwrap();
	for name in ["other/data", "other/note", "lib.rs"] {
		fs::write(folder.path().join(name), "one").unwrap();
	}
	let tree = plain_tree(folder.path()).unwrap();
	(folder, tree)
}

#[test]
fn only_the_globs_written_in_the_check_change_the_identity() {
	let (folder, tree) = project();
	let root = folder.path();
	let first = identity(root, &tree);
	assert_ne!(first, key());
	fs::write(root.join("lib.rs"), "two").unwrap();
	fs::write(root.join("other/note"), "two").unwrap();
	assert_eq!(identity(root, &tree), first);
	fs::write(root.join("other/data"), "two").unwrap();
	assert_ne!(identity(root, &tree), first);
}

#[test]
fn identity_comes_from_the_disk_not_from_an_older_listing() {
	let (folder, tree) = project();
	let root = folder.path();
	let first = identity(root, &tree);
	fs::write(root.join("other/data"), "two").unwrap();
	let fresh_tree = plain_tree(root).unwrap();
	assert_eq!(identity(root, &tree), identity(root, &fresh_tree));
	fs::remove_file(root.join("other/data")).unwrap();
	assert_ne!(identity(root, &tree), first);
}

#[test]
fn nothing_is_recorded_once_an_input_moved() {
	let (folder, tree) = project();
	let own_input = own_input(folder.path(), &tree);
	let memory = ListMemory::default();
	let guarded = GuardedMemory::new(&memory, &own_input);
	guarded.record(&key(), None).unwrap();
	guarded.set_memo(&key(), &[]).unwrap();
	assert!(guarded.passed(&key()));
	assert_eq!(guarded.memo(&key()), Some(b"memo".to_vec()));
	assert_eq!(guarded.profile(&key()), Some(PathBuf::from("profile")));
	assert_eq!(block_on(guarded.obstacle()).as_deref(), Some("obstacle"));
	fs::write(folder.path().join("other/data"), "two").unwrap();
	drop(guarded.set_memo(&key(), &[]).unwrap_err());
	assert_eq!(
		guarded.record(&key(), None).unwrap_err().to_string(),
		"other/data changed while the tests ran"
	);
	drop(guarded.set_memo(&key(), &[]).unwrap_err());
	assert_eq!(*memory.0.borrow(), ["record", "memo"]);
}
