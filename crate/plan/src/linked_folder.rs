use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use once::KeyEncoder;

use crate::disk_file::{REFUSED, content_text, is_absent};
use crate::part_draft::FORMAT_VERSION;

const ABSENT: &str = "absent";
const COUNT_LIMIT: usize = 4096;
const DOMAIN: &str = "check outside folder";
const KNOWN: &str = "known";
const MADE_LIST: [&str; 2] = [".git", "target"];
const OTHER: &str = "other";
const OVER_LIMIT: &str = "folder over the limit";
const SIZE_LIMIT: u64 = 32 * 1024 * 1024;
const STORE_FOLDER: &str = "/nix/store";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LinkedFolder {
	pub is_over_limit: bool,
	pub text: String,
}

#[derive(Debug)]
struct FolderReading {
	count: usize,
	encoder: KeyEncoder,
	size: u64,
	visited_set: BTreeSet<(u64, u64)>,
}

impl FolderReading {
	fn add_entry(&mut self, path: &Path) -> io::Result<bool> {
		self.count = self.count.saturating_add(1);
		if self.count > COUNT_LIMIT {
			return Ok(false);
		}
		if let Ok(target) = fs::read_link(path) {
			self.encoder.push_byte_list(target.as_os_str().as_bytes());
		}
		match fs::metadata(path) {
			Err(error) if is_absent(&error) => self.encoder.push_text(ABSENT),
			Err(error) if error.kind() == ErrorKind::PermissionDenied => {
				self.encoder.push_text(REFUSED);
			}
			Err(error) => return Err(error),
			Ok(metadata) if metadata.is_dir() => return self.add_folder(path, &metadata),
			Ok(metadata) if metadata.is_file() => return self.add_file(path, &metadata),
			Ok(_) => self.encoder.push_text(OTHER),
		}
		Ok(true)
	}

	fn add_file(&mut self, path: &Path, metadata: &Metadata) -> io::Result<bool> {
		self.size = self.size.saturating_add(metadata.len());
		if self.size > SIZE_LIMIT {
			return Ok(false);
		}
		let text = refusable(content_text(path))?.flatten();
		self.encoder.push_text(text.as_deref().unwrap_or(REFUSED));
		Ok(true)
	}

	fn add_folder(&mut self, folder: &Path, metadata: &Metadata) -> io::Result<bool> {
		if !self.visited_set.insert((metadata.dev(), metadata.ino())) {
			self.encoder.push_text(KNOWN);
			return Ok(true);
		}
		let Some(entry_list) = refusable(fs::read_dir(folder))? else {
			self.encoder.push_text(REFUSED);
			return Ok(true);
		};
		let mut name_list = entry_list
			.take(COUNT_LIMIT.saturating_add(1))
			.map(|entry| entry.map(|found| found.file_name()))
			.collect::<io::Result<Vec<_>>>()?;
		name_list.sort_unstable();
		self.encoder.push_count(name_list.len());
		for name in &name_list {
			self.encoder.push_byte_list(name.as_bytes());
			if !self.add_entry(&folder.join(name))? {
				return Ok(false);
			}
		}
		Ok(true)
	}
}

impl LinkedFolder {
	pub(crate) fn package(folder: &Path) -> io::Result<Option<Self>> {
		Self::without(folder, &MADE_LIST)
	}

	pub(crate) fn read(folder: &Path) -> io::Result<Option<Self>> {
		Self::without(folder, &[])
	}

	fn without(folder: &Path, made_list: &[&str]) -> io::Result<Option<Self>> {
		let Ok(metadata) = fs::metadata(folder) else {
			return Ok(None);
		};
		if !metadata.is_dir() {
			return Ok(None);
		}
		let real = fs::canonicalize(folder)?;
		if real.starts_with(STORE_FOLDER) && real != OsStr::new(STORE_FOLDER) {
			return Ok(Some(Self {
				is_over_limit: false,
				text: format!("folder {place}", place = real.display()),
			}));
		}
		let mut reading = FolderReading {
			count: 0,
			encoder: KeyEncoder::new(DOMAIN, FORMAT_VERSION),
			size: 0,
			visited_set: made_list
				.iter()
				.filter_map(|name| fs::metadata(folder.join(name)).ok())
				.map(|made| (made.dev(), made.ino()))
				.collect(),
		};
		let is_whole = reading.add_folder(folder, &metadata)?;
		Ok(Some(Self {
			is_over_limit: !is_whole,
			text: if is_whole {
				format!("folder {key}", key = reading.encoder.key())
			} else {
				OVER_LIMIT.to_owned()
			},
		}))
	}
}

fn refusable<Value>(read: io::Result<Value>) -> io::Result<Option<Value>> {
	match read {
		Ok(value) => Ok(Some(value)),
		Err(error) if is_absent(&error) || error.kind() == ErrorKind::PermissionDenied => Ok(None),
		Err(error) => Err(error),
	}
}
