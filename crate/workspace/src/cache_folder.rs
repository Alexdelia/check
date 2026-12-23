use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use environment::Caller;
use once::KeyEncoder;

use crate::RepositoryFolder;

const KEY_DOMAIN: &str = "repository";
const KEY_VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CacheFolder {
	root: PathBuf,
}

impl CacheFolder {
	#[must_use]
	pub fn find(caller: &Caller) -> Option<Self> {
		[
			("CHECK_CACHE_DIR", ""),
			("XDG_CACHE_HOME", "check"),
			("HOME", ".cache/check"),
		]
		.into_iter()
		.find_map(|(name, below)| Some(absolute(caller.variable(name)?)?.join(below)))
		.map(|root| Self::new(root.components().collect()))
	}

	#[must_use]
	pub const fn new(root: PathBuf) -> Self {
		Self { root }
	}

	#[must_use]
	pub fn repository(&self, common_dir: &Path) -> RepositoryFolder {
		let real = fs::canonicalize(common_dir).unwrap_or_else(|_| common_dir.to_path_buf());
		let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
		encoder.push_byte_list(real.as_os_str().as_bytes());
		let id = encoder.key();
		RepositoryFolder {
			id,
			path: self.root.join("repository").join(id.to_string()),
		}
	}

	#[must_use]
	pub fn root(&self) -> &Path {
		&self.root
	}

	#[must_use]
	pub fn slot(&self) -> PathBuf {
		self.root.join("slot")
	}

	#[must_use]
	pub fn verdict(&self) -> PathBuf {
		self.root.join("verdict")
	}
}

fn absolute(value: &OsStr) -> Option<&Path> {
	Some(Path::new(value)).filter(|path| path.is_absolute())
}
