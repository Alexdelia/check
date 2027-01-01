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
	_dir: TempDir,
	store: VerdictStore,
}

impl Scratch {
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
			_dir: dir,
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
