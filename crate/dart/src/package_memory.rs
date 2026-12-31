use std::io;

use once::Key;

pub trait PackageMemory {
	fn keep(&self, name: &Key, value: &[u8]) -> io::Result<()>;

	fn value(&self, name: &Key) -> io::Result<Option<Vec<u8>>>;
}
