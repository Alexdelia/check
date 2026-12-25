use std::collections::BTreeMap;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::thread;

use capture::LocalFuture;
use once::Key;
use tree::{Entry, EntryKind, ObjectId};

use crate::file_stamp::FileStamp;
use crate::give_way::give_way;
use crate::worker_count::worker_count;
use crate::{TestMemory, TestRequest};

const FILE_PER_WORKER: usize = 32;
const LARGE_SIZE: u64 = 1 << 20;
const MEMO_DOMAIN: &str = "check-rust-large-input";

#[derive(Debug, Default)]
pub(crate) struct DiskInput(BTreeMap<PathBuf, DiskFile>);

#[derive(Clone, Copy, Debug)]
struct DiskFile {
	id: Option<ObjectId>,
	stamp: Option<FileStamp>,
}

#[derive(Debug)]
struct Unread<'tree> {
	entry: &'tree Entry,
	path: &'tree Path,
	place: PathBuf,
	stamp: Option<FileStamp>,
}

impl DiskInput {
	fn has_moved(&self, root: &Path, path: &Path) -> bool {
		self.0
			.get(path)
			.is_some_and(|file| file.stamp != FileStamp::of_path(&root.join(path)))
	}

	pub(crate) fn id(&self, path: &Path) -> Option<ObjectId> {
		self.0.get(path)?.id
	}

	pub(crate) fn id_map(&self) -> BTreeMap<PathBuf, ObjectId> {
		self.0
			.iter()
			.filter_map(|(path, file)| Some((path.clone(), file.id?)))
			.collect()
	}

	pub(crate) fn moved<'path>(
		&self,
		root: &Path,
		path_list: &'path [PathBuf],
	) -> Option<&'path Path> {
		path_list
			.iter()
			.map(PathBuf::as_path)
			.find(|path| self.has_moved(root, path))
	}

	pub(crate) fn read<'run>(
		request: &'run TestRequest<'run>,
		memory: &'run dyn TestMemory,
	) -> LocalFuture<'run, Self> {
		Box::pin(async move {
			let unread_list: Vec<Unread<'_>> = request
				.tree
				.iter()
				.map(|(path, entry)| Unread::new(request.root, path, entry))
				.collect();
			let mut file_map = BTreeMap::new();
			for batch in unread_list.chunks(worker_count().saturating_mul(FILE_PER_WORKER)) {
				let known_list: Vec<Option<ObjectId>> =
					batch.iter().map(|unread| unread.known(memory)).collect();
				let id_list = read_batch(batch, &known_list);
				for ((unread, known), id) in batch.iter().zip(known_list).zip(id_list) {
					if known.is_none() {
						unread.remember(memory, id);
					}
					let _: Option<DiskFile> = file_map.insert(
						unread.path.to_path_buf(),
						DiskFile {
							id,
							stamp: unread.stamp,
						},
					);
				}
				give_way().await;
			}
			Self(file_map)
		})
	}
}

impl<'tree> Unread<'tree> {
	fn id(&self) -> Option<ObjectId> {
		let format = self.entry.id.format();
		match self.entry.kind {
			EntryKind::Executable | EntryKind::File => fs::read(&self.place)
				.ok()
				.map(|content| ObjectId::of_blob(format, &content)),
			EntryKind::Submodule => Some(self.entry.id),
			EntryKind::Symlink => fs::read_link(&self.place)
				.ok()
				.map(|target| ObjectId::of_blob(format, target.as_os_str().as_bytes())),
		}
	}

	fn known(&self, memory: &dyn TestMemory) -> Option<ObjectId> {
		let memo = memory.memo(&self.memo_name()?)?;
		ObjectId::parse(&memo).filter(|id| id.format() == self.entry.id.format())
	}

	fn memo_name(&self) -> Option<Key> {
		self.stamp
			.filter(|stamp| self.entry.kind.is_regular() && stamp.size() >= LARGE_SIZE)
			.map(|stamp| stamp.memo_name(MEMO_DOMAIN, &self.place))
	}

	fn new(root: &Path, path: &'tree Path, entry: &'tree Entry) -> Self {
		let place = root.join(path);
		Self {
			entry,
			path,
			stamp: FileStamp::of_path(&place),
			place,
		}
	}

	fn remember(&self, memory: &dyn TestMemory, id: Option<ObjectId>) {
		if let Some((name, known)) = self.memo_name().zip(id) {
			let _: Option<()> = memory.set_memo(&name, known.to_string().as_bytes()).ok();
		}
	}
}

fn read_batch(batch: &[Unread<'_>], known_list: &[Option<ObjectId>]) -> Vec<Option<ObjectId>> {
	let mut slot_list = known_list.to_vec();
	thread::scope(|scope| {
		for (part, slot_part) in batch
			.chunks(FILE_PER_WORKER)
			.zip(slot_list.chunks_mut(FILE_PER_WORKER))
		{
			drop(scope.spawn(|| {
				for (unread, slot) in part.iter().zip(slot_part) {
					*slot = slot.or_else(|| unread.id());
				}
			}));
		}
	});
	slot_list
}
