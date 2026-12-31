use std::cell::RefCell;
use std::future::ready;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use capture::LocalFuture;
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

impl StoredTestMemory {
	fn system_time(&self) -> io::Result<SystemTime> {
		SystemTime::try_from(self.now).map_err(io::Error::other)
	}
}

impl TestMemory for StoredTestMemory {
	fn memo(&self, name: &Key) -> Option<Vec<u8>> {
		self.store.value(&memo_key(name), self.now).ok().flatten()
	}

	fn obstacle(&self) -> LocalFuture<'_, Option<String>> {
		Box::pin(ready(None))
	}

	fn passed(&self, key: &Key) -> bool {
		self.memory
			.borrow()
			.recall(key, self.now)
			.is_ok_and(|recall| recall == Recall::Passed)
	}

	fn profile(&self, key: &Key) -> Option<PathBuf> {
		ProfileFolder(&self.profile).find(key, self.system_time().ok()?)
	}

	fn record(&self, key: &Key, profile: Option<&Path>) -> io::Result<()> {
		if let Some(path) = profile {
			ProfileFolder(&self.profile).keep(key, path, self.system_time()?)?;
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
