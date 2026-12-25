use std::fs::{self, Metadata};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, on_thread};
use once::Key;
use rust::identity_with_input;
use setting::Check;
use tree::{Entry, EntryKind, ObjectId, Tree};

const NEGATION: char = '!';

#[derive(Debug)]
pub(crate) struct OwnInput {
	root: PathBuf,
	stamp_list: Vec<(PathBuf, Option<Stamp>)>,
	tree: Tree,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Stamp {
	changed: (i64, i64),
	device: u64,
	inode: u64,
	modified: (i64, i64),
	size: u64,
}

impl OwnInput {
	fn from_disk(root: PathBuf, entry_list: Vec<(PathBuf, Entry)>) -> Self {
		let stamp_list = entry_list
			.iter()
			.map(|(path, _)| (path.clone(), Stamp::of_path(&root.join(path))))
			.collect();
		let tree = Tree::from_entry_list(
			entry_list
				.into_iter()
				.filter_map(|(path, entry)| {
					let id = disk_id(&root.join(&path), &entry)?;
					Some((path, Entry { id, ..entry }))
				})
				.collect(),
		);
		Self {
			root,
			stamp_list,
			tree,
		}
	}

	pub(crate) fn identity(&self, identity: &Key) -> Key {
		identity_with_input(identity, &self.tree, &|_| true)
	}

	pub(crate) fn moved(&self) -> Option<&Path> {
		self.stamp_list
			.iter()
			.find(|(path, stamp)| Stamp::of_path(&self.root.join(path)) != *stamp)
			.map(|(path, _)| path.as_path())
	}

	pub(crate) fn read<'run>(
		check: &'run Check,
		root: &'run Path,
		tree: &'run Tree,
	) -> LocalFuture<'run, io::Result<Self>> {
		Box::pin(async move {
			let entry_list: Vec<(PathBuf, Entry)> = tree
				.iter()
				.filter(|(path, _)| is_own(check, path))
				.map(|(path, entry)| (path.to_path_buf(), *entry))
				.collect();
			let own_root = root.to_path_buf();
			on_thread(move || Self::from_disk(own_root, entry_list)).await
		})
	}
}

impl Stamp {
	fn of(metadata: &Metadata) -> Self {
		Self {
			changed: (metadata.ctime(), metadata.ctime_nsec()),
			device: metadata.dev(),
			inode: metadata.ino(),
			modified: (metadata.mtime(), metadata.mtime_nsec()),
			size: metadata.size(),
		}
	}

	fn of_path(path: &Path) -> Option<Self> {
		fs::symlink_metadata(path)
			.ok()
			.map(|metadata| Self::of(&metadata))
	}
}

fn disk_id(place: &Path, entry: &Entry) -> Option<ObjectId> {
	let format = entry.id.format();
	match entry.kind {
		EntryKind::Executable | EntryKind::File => fs::read(place)
			.ok()
			.map(|content| ObjectId::of_blob(format, &content)),
		EntryKind::Submodule => Some(entry.id),
		EntryKind::Symlink => fs::read_link(place)
			.ok()
			.map(|target| ObjectId::of_blob(format, target.as_os_str().as_bytes())),
	}
}

fn is_own(check: &Check, path: &Path) -> bool {
	let (taken_list, wanted_list): (Vec<_>, Vec<_>) = check
		.glob_list
		.iter()
		.partition(|glob| glob.pattern.starts_with(NEGATION));
	wanted_list.iter().any(|glob| glob.rule.selects(path))
		&& !taken_list.iter().any(|glob| glob.rule.selects(path))
}
