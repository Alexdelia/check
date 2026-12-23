use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use once::{Key, KeyEncoder, Store};
use rust::TestMemory;
use verdict::{CheckMemory, Recall};

use crate::profile_folder::ProfileFolder;

const MEMO_DOMAIN: &str = "check judge test memo";
const VERSION: u32 = 1;

#[derive(Debug)]
pub struct StoredTestMemory {
	pub memory: RefCell<CheckMemory>,
	pub now: Timestamp,
	pub profile: PathBuf,
	pub store: Store,
}

impl TestMemory for StoredTestMemory {
	fn memo(&self, name: &Key) -> Option<Vec<u8>> {
		self.store.value(&memo_key(name), self.now).ok().flatten()
	}

	fn passed(&self, key: &Key) -> bool {
		self.memory
			.borrow()
			.recall(key, self.now)
			.is_ok_and(|recall| recall == Recall::Passed)
	}

	fn profile(&self, key: &Key) -> Option<PathBuf> {
		ProfileFolder(&self.profile).find(key, self.now.into())
	}

	fn record(&self, key: &Key, profile: Option<&Path>) -> io::Result<()> {
		if let Some(path) = profile {
			ProfileFolder(&self.profile).keep(key, path, self.now.into())?;
		}
		self.memory.borrow_mut().keep_pass(&[*key], self.now)
	}

	fn set_memo(&self, name: &Key, value: &[u8]) -> io::Result<()> {
		self.store.put_value(&memo_key(name), value)
	}
}

fn memo_key(name: &Key) -> Key {
	let mut encoder = KeyEncoder::new(MEMO_DOMAIN, VERSION);
	encoder.push_key(name);
	encoder.key()
}
