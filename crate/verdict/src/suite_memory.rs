use std::io;

use jiff::Timestamp;
use once::{Key, Store};

pub type Change<'call> = dyn Fn(Option<&[u8]>) -> Vec<u8> + 'call;

pub trait SuiteMemory {
	fn change(&self, name: &Key, change: &Change<'_>) -> io::Result<()>;

	fn value(&self, name: &Key) -> io::Result<Option<Vec<u8>>>;
}

#[derive(Clone, Debug)]
pub struct StoredSuiteMemory {
	pub now: Timestamp,
	pub store: Store,
}

impl SuiteMemory for StoredSuiteMemory {
	fn change(&self, name: &Key, change: &Change<'_>) -> io::Result<()> {
		self.store.change_record(name, change, self.now)
	}

	fn value(&self, name: &Key) -> io::Result<Option<Vec<u8>>> {
		Ok(self.store.record_list(name)?.pop())
	}
}
