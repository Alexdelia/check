use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use workspace::CacheFolder;

use crate::folder_content::{byte_count, entry_list, newest_change};

const PLACE_FILE: &str = "place";
const REPOSITORY_FOLDER: &str = "repository";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CachedRepository {
	pub folder: PathBuf,
	pub place: Option<PathBuf>,
}

impl CachedRepository {
	pub(crate) fn byte_count(&self) -> u64 {
		byte_count(&self.folder)
	}

	pub(crate) fn list(cache: &CacheFolder) -> Vec<Self> {
		let mut found: Vec<Self> = entry_list(&cache.root().join(REPOSITORY_FOLDER))
			.iter()
			.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
			.map(|entry| Self::read(entry.path()))
			.collect();
		found.sort_unstable_by(|left, right| left.shown().cmp(right.shown()));
		found
	}

	fn read(folder: PathBuf) -> Self {
		let place = fs::read(folder.join(PLACE_FILE))
			.ok()
			.map(|byte_list| PathBuf::from(OsString::from_vec(byte_list)));
		Self { folder, place }
	}

	pub(crate) fn remove_if_empty(&self) {
		let only_place = entry_list(&self.folder)
			.iter()
			.all(|entry| entry.file_name() == PLACE_FILE);
		if only_place {
			let _: Option<()> = fs::remove_file(self.folder.join(PLACE_FILE)).ok();
			let _: Option<()> = fs::remove_dir(&self.folder).ok();
		}
	}

	pub(crate) fn shown(&self) -> &Path {
		self.place.as_deref().unwrap_or(&self.folder)
	}

	pub(crate) fn used(&self) -> Option<SystemTime> {
		entry_list(&self.folder)
			.iter()
			.filter(|entry| entry.file_name() != PLACE_FILE)
			.flat_map(|part| {
				entry_list(&part.path())
					.into_iter()
					.filter_map(|entry| newest_change(&entry.path()))
					.chain(newest_change(&part.path()))
			})
			.max()
	}
}

pub(crate) fn note_place(cache: &CacheFolder, common_dir: &Path, root: &Path) -> io::Result<()> {
	let folder = cache.repository(common_dir).path;
	let file = folder.join(PLACE_FILE);
	if !folder.is_dir() || file.exists() {
		return Ok(());
	}
	fs::write(file, root.as_os_str().as_bytes())
}
