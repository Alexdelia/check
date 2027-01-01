use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use tree::DraftLedger;

const KEY_DOMAIN: &str = "lane";
const KEY_VERSION: u32 = 1;
const LISTING_DOMAIN: &str = "listing";
const PLAIN_NAME_LENGTH: usize = 100;
const WORKTREE_DOMAIN: &str = "worktree";
const WORKTREE_VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryFolder {
	pub id: Key,
	pub path: PathBuf,
	pub snapshot: PathBuf,
}

impl RepositoryFolder {
	#[must_use]
	pub fn draft(&self) -> DraftLedger {
		DraftLedger::new(self.path.join("draft"))
	}

	#[must_use]
	pub fn lane(&self, name: &str) -> PathBuf {
		let stem = if is_plain(name) {
			name.to_owned()
		} else {
			hashed(name)
		};
		self.path.join("lane").join(format!("{stem}.lock"))
	}

	#[must_use]
	pub fn listing(&self, root: &Path) -> PathBuf {
		let mut encoder = KeyEncoder::new(LISTING_DOMAIN, KEY_VERSION);
		encoder.push_byte_list(root.as_os_str().as_bytes());
		self.path.join("listing").join(encoder.key().to_string())
	}

	#[must_use]
	pub fn root(&self) -> &Path {
		&self.path
	}

	#[must_use]
	pub fn scan(&self) -> PathBuf {
		self.path.join("scan")
	}

	#[must_use]
	pub fn selection(&self) -> PathBuf {
		self.path.join("selection")
	}

	#[must_use]
	pub fn setting(&self) -> PathBuf {
		self.path.join("setting")
	}

	#[must_use]
	pub fn shell(&self) -> PathBuf {
		self.path.join("shell")
	}

	#[must_use]
	pub fn snapshot(&self) -> PathBuf {
		self.snapshot.clone()
	}

	#[must_use]
	pub fn temporary(&self) -> PathBuf {
		self.path.join("temporary")
	}

	#[must_use]
	pub fn terminal(&self) -> PathBuf {
		self.path.join("terminal.json")
	}

	#[must_use]
	pub fn tree(&self) -> PathBuf {
		self.path.join("tree")
	}

	#[must_use]
	pub fn worktree(&self, root: &Path) -> PathBuf {
		let real = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
		let mut encoder = KeyEncoder::new(WORKTREE_DOMAIN, WORKTREE_VERSION);
		encoder.push_byte_list(real.as_os_str().as_bytes());
		self.path.join("worktree").join(encoder.key().to_string())
	}
}

fn hashed(name: &str) -> String {
	let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
	encoder.push_text(name);
	format!("~{key}", key = encoder.key())
}

fn is_plain(name: &str) -> bool {
	!name.is_empty()
		&& name.len() <= PLAIN_NAME_LENGTH
		&& !name.starts_with('.')
		&& name
			.bytes()
			.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'))
}
