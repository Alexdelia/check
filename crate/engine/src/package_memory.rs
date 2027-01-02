use std::io;
use std::path::{Path, PathBuf};

use capture::LocalFuture;
use judge::StoredTestMemory;
use once::Key;
use rust::TestMemory;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::storing_obstacle::storing_obstacle;

pub(crate) struct PackageMemory<'call> {
	pub execution: &'call Execution<'call>,
	pub job: &'call CheckJob<'call>,
	pub memory: StoredTestMemory,
}

impl TestMemory for PackageMemory<'_> {
	fn memo(&self, name: &Key) -> Option<Vec<u8>> {
		self.memory.memo(name)
	}

	fn obstacle(&self) -> LocalFuture<'_, Option<String>> {
		storing_obstacle(self.job, self.execution)
	}

	fn passed(&self, key: &Key) -> bool {
		self.memory.passed(key)
	}

	fn profile(&self, key: &Key) -> Option<PathBuf> {
		self.memory.profile(key)
	}

	fn record(&self, key: &Key, profile: Option<&Path>) -> io::Result<()> {
		self.memory.record(key, profile)
	}

	fn set_memo(&self, name: &Key, value: &[u8]) -> io::Result<()> {
		self.memory.set_memo(name, value)
	}
}
