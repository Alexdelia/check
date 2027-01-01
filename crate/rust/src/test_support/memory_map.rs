use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::future::ready;
use std::io;
use std::path::{Path, PathBuf};

use capture::LocalFuture;
use once::Key;
use tempfile::TempDir;

use crate::TestMemory;

pub(crate) struct MemoryMap {
	folder: TempDir,
	is_full: Cell<bool>,
	memo_map: RefCell<HashMap<Key, Vec<u8>>>,
	obstacle: RefCell<Option<String>>,
	pass_map: RefCell<HashMap<Key, Option<PathBuf>>>,
}

impl MemoryMap {
	pub(crate) fn fill(&self) {
		self.is_full.set(true);
	}

	pub(crate) fn forget_profile(&self) {
		self.pass_map
			.borrow_mut()
			.values_mut()
			.for_each(|profile| *profile = None);
	}

	pub(crate) fn new() -> Self {
		Self {
			folder: TempDir::new().unwrap(),
			is_full: Cell::new(false),
			memo_map: RefCell::default(),
			obstacle: RefCell::default(),
			pass_map: RefCell::default(),
		}
	}

	pub(crate) fn pass_count(&self) -> usize {
		self.pass_map.borrow().len()
	}

	pub(crate) fn refuse(&self, cause: &str) {
		drop(self.obstacle.replace(Some(cause.to_owned())));
	}

	fn space(&self) -> io::Result<()> {
		if self.is_full.get() {
			Err(io::Error::other("disk full"))
		} else {
			Ok(())
		}
	}
}

impl TestMemory for MemoryMap {
	fn memo(&self, name: &Key) -> Option<Vec<u8>> {
		self.memo_map.borrow().get(name).cloned()
	}

	fn obstacle(&self) -> LocalFuture<'_, Option<String>> {
		Box::pin(ready(self.obstacle.borrow().clone()))
	}

	fn passed(&self, key: &Key) -> bool {
		self.pass_map.borrow().contains_key(key)
	}

	fn profile(&self, key: &Key) -> Option<PathBuf> {
		self.pass_map.borrow().get(key).cloned().flatten()
	}

	fn record(&self, key: &Key, profile: Option<&Path>) -> io::Result<()> {
		self.space()?;
		let stored = profile.map(|path| {
			let kept = self.folder.path().join(key.to_string());
			let _: u64 = fs::copy(path, &kept).unwrap();
			kept
		});
		drop(self.pass_map.borrow_mut().insert(*key, stored));
		Ok(())
	}

	fn set_memo(&self, name: &Key, value: &[u8]) -> io::Result<()> {
		self.space()?;
		drop(self.memo_map.borrow_mut().insert(*name, value.to_vec()));
		Ok(())
	}
}
