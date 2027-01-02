use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use lockfile::LockFile;
use once::KeyEncoder;

use crate::held_folder::HeldFolder;
use crate::private_folder::{CREATION_LOCK_NAME, sweep};
use crate::private_parent::private_parent;
use crate::real_folder::ensure_real_folder;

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
	folder: HeldFolder,
	temporary: PathBuf,
}

impl LeasedFolder {
	fn emptied(&self) -> io::Result<()> {
		self.folder.make_empty(TEMPORARY)
	}

	fn of(folder: &Path, root: &Path) -> io::Result<Option<Self>> {
		let temporary = folder.join(TEMPORARY);
		let lease = folder.join(LEASE_NAME);
		ensure_real_folder(folder)?;
		let refused = |error| not_prepared(folder, &error);
		let held = HeldFolder::of(folder).map_err(refused)?;
		if lease.is_symlink() {
			fs::remove_file(&lease)?;
		}
		let Some(lock) = LockFile::try_exclusive(&lease)? else {
			return Ok(None);
		};
		lock.rewrite(root.as_os_str().as_bytes())?;
		let leased = Self {
			_lock: lock,
			folder: held,
			temporary,
		};
		leased
			.emptied()
			.map_err(|error| not_prepared(&leased.temporary, &error))?;
		Ok(Some(leased))
	}

	pub(crate) fn take(parent: &Path, root: &Path, check: &str) -> io::Result<Self> {
		let own = private_parent(parent)?;
		let _creation = LockFile::exclusive(&parent.join(CREATION_LOCK_NAME))?;
		sweep(parent, &own);
		let name = letter_text(root, check);
		let mut refusal = None;
		for number in 1..=SHARE_LIMIT {
			let folder = if number == 1 {
				parent.join(&name)
			} else {
				parent.join(format!("{name}-{number}"))
			};
			match Self::of(&folder, root) {
				Ok(Some(leased)) => return Ok(leased),
				Ok(None) => {}
				Err(error) => refusal = refusal.or(Some(error)),
			}
		}
		Err(refusal.unwrap_or_else(|| {
			io::Error::new(
				ErrorKind::ResourceBusy,
				format!(
					"{SHARE_LIMIT} runs of {check} hold their temporary folder in {parent}",
					parent = parent.display()
				),
			)
		}))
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

fn not_prepared(folder: &Path, error: &io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("{folder}: {error}", folder = folder.display()),
	)
}
