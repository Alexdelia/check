use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use lockfile::LockFile;
use once::KeyEncoder;

use crate::private_folder::{CREATION_LOCK_NAME, sweep};
use crate::private_parent::private_parent;
use crate::real_folder::{empty_real_folder, ensure_real_folder};

const DOMAIN: &str = "check temporary folder";
const DOMAIN_VERSION: u32 = 1;
const ENDING_PREFIX_LIST: [&str; 2] = ["nix-build-", "nix-shell."];
pub(crate) const LEASE_NAME: &str = "lease";
const LETTER_COUNT: usize = 8;
const SHARE_LIMIT: u32 = 100;
const TEMPORARY: &str = "tmp";

#[derive(Debug)]
pub(crate) struct LeasedFolder {
	_lock: LockFile,
	temporary: PathBuf,
}

impl LeasedFolder {
	fn emptied(&self) -> io::Result<()> {
		ensure_real_folder(&self.temporary)?;
		empty_real_folder(&self.temporary)
	}

	fn of(folder: &Path, root: &Path) -> io::Result<Option<Self>> {
		let temporary = folder.join(TEMPORARY);
		let lease = folder.join(LEASE_NAME);
		ensure_real_folder(folder)?;
		if lease.is_symlink() {
			fs::remove_file(&lease)?;
		}
		let Some(lock) = LockFile::try_exclusive(&lease)? else {
			return Ok(None);
		};
		lock.rewrite(root.as_os_str().as_bytes())?;
		let leased = Self {
			_lock: lock,
			temporary,
		};
		ensure_real_folder(&leased.temporary)?;
		Ok(leased.emptied().is_ok().then_some(leased))
	}

	pub(crate) fn take(parent: &Path, root: &Path, check: &str) -> io::Result<Self> {
		let own = private_parent(parent)?;
		let _creation = LockFile::exclusive(&parent.join(CREATION_LOCK_NAME))?;
		sweep(parent, &own);
		let name = letter_text(root, check);
		for number in 1..=SHARE_LIMIT {
			let folder = if number == 1 {
				parent.join(&name)
			} else {
				parent.join(format!("{name}-{number}"))
			};
			if let Some(leased) = Self::of(&folder, root)? {
				return Ok(leased);
			}
		}
		Err(io::Error::new(
			ErrorKind::ResourceBusy,
			format!(
				"{SHARE_LIMIT} runs of {check} hold their temporary folder in {parent}",
				parent = parent.display()
			),
		))
	}

	pub(crate) fn temporary(&self) -> &Path {
		&self.temporary
	}
}

impl Drop for LeasedFolder {
	fn drop(&mut self) {
		let _: Option<()> = self.emptied().ok();
	}
}

pub(crate) fn lasting_parent(parent: &Path) -> PathBuf {
	let lasting = || {
		let temporary = parent.parent()?;
		let name = temporary.file_name()?.to_str()?;
		ENDING_PREFIX_LIST
			.iter()
			.any(|prefix| name.starts_with(prefix))
			.then(|| Some(temporary.parent()?.join(parent.file_name()?)))?
	};
	lasting().unwrap_or_else(|| parent.to_path_buf())
}

fn letter_text(root: &Path, check: &str) -> String {
	let mut encoder = KeyEncoder::new(DOMAIN, DOMAIN_VERSION);
	encoder.push_text(&root.to_string_lossy());
	encoder.push_text(check);
	encoder
		.key()
		.to_string()
		.chars()
		.take(LETTER_COUNT)
		.collect()
}
