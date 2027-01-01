use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;

use once::Key;

use crate::PackageMemory;

#[derive(Default)]
pub(crate) struct KeptValue {
	pub is_broken: Cell<bool>,
	pub value_map: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl PackageMemory for KeptValue {
	fn keep(&self, name: &Key, value: &[u8]) -> io::Result<()> {
		if self.is_broken.get() {
			return Err(io::Error::other("full"));
		}
		drop(
			self.value_map
				.borrow_mut()
				.insert(name.to_string(), value.to_vec()),
		);
		Ok(())
	}

	fn value(&self, name: &Key) -> io::Result<Option<Vec<u8>>> {
		if self.is_broken.get() {
			return Err(io::Error::other("lost"));
		}
		Ok(self.value_map.borrow().get(&name.to_string()).cloned())
	}
}
