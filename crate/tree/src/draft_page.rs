use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process;

use lockfile::LockFile;

const ATTEMPT_LIMIT: usize = 1000;
const RECORD_END: u8 = 0;

#[derive(Debug)]
pub struct DraftPage {
	_lock: LockFile,
	file: File,
	path: PathBuf,
}

impl DraftPage {
	pub fn add(&self, draft: &Path) -> io::Result<()> {
		if is_present(draft) {
			return Err(ErrorKind::AlreadyExists.into());
		}
		let mut record = draft.as_os_str().as_bytes().to_vec();
		record.push(RECORD_END);
		(&self.file).write_all(&record)
	}

	pub(crate) fn new(folder: &Path) -> io::Result<Self> {
		for number in 0..ATTEMPT_LIMIT {
			fs::create_dir_all(folder)?;
			let path = folder.join(format!("{process}-{number}", process = process::id()));
			if is_present(&path) {
				continue;
			}
			if let Some(lock) = LockFile::try_exclusive(&path)? {
				let file = OpenOptions::new().append(true).open(&path)?;
				return Ok(Self {
					_lock: lock,
					file,
					path,
				});
			}
		}
		Err(io::Error::other(format!(
			"no free name in {folder}",
			folder = folder.display()
		)))
	}
}

impl Drop for DraftPage {
	fn drop(&mut self) {
		if !draft_list(&self.path).iter().any(|draft| is_present(draft)) {
			let _: Option<()> = fs::remove_file(&self.path).ok();
		}
	}
}

pub(crate) fn draft_list(page: &Path) -> Vec<PathBuf> {
	fs::read(page)
		.unwrap_or_default()
		.split_inclusive(|byte| *byte == RECORD_END)
		.filter_map(|record| record.strip_suffix(&[RECORD_END]))
		.map(|name| PathBuf::from(OsStr::from_bytes(name)))
		.collect()
}

pub(crate) fn is_present(path: &Path) -> bool {
	fs::symlink_metadata(path).is_ok()
}

pub(crate) fn record_text(draft_list: &[PathBuf]) -> Vec<u8> {
	draft_list
		.iter()
		.flat_map(|draft| {
			draft
				.as_os_str()
				.as_bytes()
				.iter()
				.copied()
				.chain([RECORD_END])
		})
		.collect()
}
