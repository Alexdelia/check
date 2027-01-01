use std::fs;
use std::future::ready;
use std::io;
use std::path::{Path, PathBuf};

use capture::LocalFuture;
use once::Key;
use rust::TestMemory;

#[derive(Debug)]
pub(crate) struct FolderMemory(PathBuf);

impl FolderMemory {
	pub(crate) fn new(root: PathBuf) -> Self {
		for name in ["memo", "pass", "profile"] {
			fs::create_dir_all(root.join(name)).unwrap();
		}
		Self(root)
	}

	fn path(&self, name: &str, key: &Key) -> PathBuf {
		self.0.join(name).join(key.to_string())
	}
}

impl TestMemory for FolderMemory {
	fn memo(&self, name: &Key) -> Option<Vec<u8>> {
		fs::read(self.path("memo", name)).ok()
	}

	fn obstacle(&self) -> LocalFuture<'_, Option<String>> {
		Box::pin(ready(None))
	}

	fn passed(&self, key: &Key) -> bool {
		self.path("pass", key).exists()
	}

	fn profile(&self, key: &Key) -> Option<PathBuf> {
		Some(self.path("profile", key)).filter(|path| path.exists())
	}

	fn record(&self, key: &Key, profile: Option<&Path>) -> io::Result<()> {
		if let Some(path) = profile {
			let _: u64 = fs::copy(path, self.path("profile", key))?;
		}
		fs::write(self.path("pass", key), [])
	}

	fn set_memo(&self, name: &Key, value: &[u8]) -> io::Result<()> {
		fs::write(self.path("memo", name), value)
	}
}
