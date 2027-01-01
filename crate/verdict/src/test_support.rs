use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use clock::ManualClock;
use finding::Finding;
use jiff::Timestamp;
use once::{Key, KeyEncoder, Store};
use tempfile::TempDir;

use crate::{CheckMemory, Failure, VerdictStore};

pub(crate) const NOW: Timestamp = Timestamp::constant(1_700_000_000, 0);

#[derive(Debug)]
pub(crate) struct Scratch {
	dir: TempDir,
	store: VerdictStore,
}

impl Scratch {
	pub(crate) fn file_count(&self) -> usize {
		let mut folder_list = vec![self.dir.path().to_path_buf()];
		let mut file_list = Vec::new();
		while let Some(folder) = folder_list.pop() {
			for entry in fs::read_dir(folder).unwrap() {
				let path = entry.unwrap().path();
				if path.is_dir() {
					folder_list.push(path);
				} else {
					file_list.push(path);
				}
			}
		}
		file_list.len()
	}

	pub(crate) fn folder(&self) -> PathBuf {
		self.dir.path().to_path_buf()
	}

	pub(crate) fn memory(&self) -> CheckMemory {
		self.store.memory(&key("identity"), None).unwrap()
	}

	pub(crate) fn memory_for(&self, limit: Duration) -> CheckMemory {
		self.store.memory(&key("identity"), Some(limit)).unwrap()
	}

	pub(crate) fn new() -> Self {
		let dir = tempfile::tempdir().unwrap();
		let clock = Arc::new(ManualClock::at(NOW));
		let store = Store::open_with_clock(&dir.path().join("cache"), clock);
		Self {
			dir,
			store: VerdictStore::new(store),
		}
	}

	pub(crate) fn store(&self) -> &VerdictStore {
		&self.store
	}
}

pub(crate) fn failure(message: &str) -> Failure {
	Failure {
		finding_list: vec![Finding::error(message).at("src/a.rs").line(3)],
		text: format!("tool said {message}"),
		..Failure::default()
	}
}

pub(crate) fn key(name: &str) -> Key {
	KeyEncoder::new(name, 1).key()
}
