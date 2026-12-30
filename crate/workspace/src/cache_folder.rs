use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use environment::Caller;
use once::KeyEncoder;

use crate::{OpenError, RepositoryFolder};

const KEY_DOMAIN: &str = "repository";
const KEY_VERSION: u32 = 1;
const OWN_VARIABLE: &str = "CHECK_CACHE_DIR";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CacheFolder {
	root: PathBuf,
	snapshot_root: Option<PathBuf>,
}

impl CacheFolder {
	pub fn find(caller: &Caller) -> Result<Option<Self>, OpenError> {
		if let Some(own) = caller.variable(OWN_VARIABLE).filter(|own| !own.is_empty())
			&& absolute(own).is_none()
		{
			return Err(OpenError::usage(&format!(
				"{OWN_VARIABLE} is not an absolute path: {own}",
				own = own.display()
			)));
		}
		Ok([
			(OWN_VARIABLE, ""),
			("XDG_CACHE_HOME", "check"),
			("HOME", ".cache/check"),
		]
		.into_iter()
		.find_map(|(name, below)| Some(absolute(caller.variable(name)?)?.join(below)))
		.map(|root| Self::new(root.components().collect())))
	}

	#[must_use]
	pub const fn new(root: PathBuf) -> Self {
		Self {
			root,
			snapshot_root: None,
		}
	}

	#[must_use]
	pub fn repository(&self, common_dir: &Path) -> RepositoryFolder {
		let real = fs::canonicalize(common_dir).unwrap_or_else(|_| common_dir.to_path_buf());
		let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
		encoder.push_byte_list(real.as_os_str().as_bytes());
		let id = encoder.key();
		let path = self.root.join("repository").join(id.to_string());
		RepositoryFolder {
			id,
			snapshot: self.snapshot_root.as_ref().map_or_else(
				|| path.join("snapshot"),
				|snapshot_root| snapshot_root.join(id.to_string()),
			),
			path,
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
	pub fn snapshot_root(&self) -> Option<&Path> {
		self.snapshot_root.as_deref()
	}

	#[must_use]
	pub fn verdict(&self) -> PathBuf {
		self.root.join("verdict")
	}

	#[must_use]
	pub fn with_snapshot_root(self, snapshot_root: PathBuf) -> Self {
		Self {
			snapshot_root: Some(snapshot_root),
			..self
		}
	}
}

fn absolute(value: &OsStr) -> Option<&Path> {
	Some(Path::new(value)).filter(|path| path.is_absolute())
}
