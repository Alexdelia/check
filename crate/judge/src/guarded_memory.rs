use std::io;
use std::path::{Path, PathBuf};

use capture::LocalFuture;
use once::Key;
use rust::TestMemory;

use crate::own_input::OwnInput;

pub(crate) struct GuardedMemory<'run> {
	memory: &'run dyn TestMemory,
	own_input: &'run OwnInput,
}

impl<'run> GuardedMemory<'run> {
	pub(crate) const fn new(memory: &'run dyn TestMemory, own_input: &'run OwnInput) -> Self {
		Self { memory, own_input }
	}

	fn steady(&self) -> io::Result<&dyn TestMemory> {
		self.own_input.moved().map_or(Ok(self.memory), |path| {
			Err(io::Error::other(format!(
				"{path} changed while the tests ran",
				path = path.display()
			)))
		})
	}
}

impl TestMemory for GuardedMemory<'_> {
	fn memo(&self, name: &Key) -> Option<Vec<u8>> {
		self.memory.memo(name)
	}

	fn obstacle(&self) -> LocalFuture<'_, Option<String>> {
		self.memory.obstacle()
	}

	fn passed(&self, key: &Key) -> bool {
		self.memory.passed(key)
	}

	fn profile(&self, key: &Key) -> Option<PathBuf> {
		self.memory.profile(key)
	}

	fn record(&self, key: &Key, profile: Option<&Path>) -> io::Result<()> {
		self.steady()?.record(key, profile)
	}

	fn set_memo(&self, name: &Key, value: &[u8]) -> io::Result<()> {
		self.steady()?.set_memo(name, value)
	}
}
