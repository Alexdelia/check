use std::io;
use std::path::{Path, PathBuf};

use capture::LocalFuture;
use once::Key;

pub trait TestMemory {
	fn memo(&self, name: &Key) -> Option<Vec<u8>>;
	fn obstacle(&self) -> LocalFuture<'_, Option<String>>;
	fn passed(&self, key: &Key) -> bool;
	fn profile(&self, key: &Key) -> Option<PathBuf>;
	fn record(&self, key: &Key, profile: Option<&Path>) -> io::Result<()>;
	fn set_memo(&self, name: &Key, value: &[u8]) -> io::Result<()>;
}
