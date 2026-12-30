use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::{self, Metadata, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use crate::git::Git;
use crate::place::removed;
use crate::trouble::{Attempt, OnDisk as _};

const EXECUTABLE: u32 = 0o100;
const MODE: u32 = 0o7777;
const NANOSECOND: i128 = 1_000_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FileKind {
	File,
	Folder,
	Link,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FileState {
	pub content: Vec<u8>,
	pub inode: u64,
	pub kind: FileKind,
	pub mode: u32,
	pub time: i128,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct TreeState {
	pub file_map: BTreeMap<PathBuf, FileState>,
	pub tracked_set: BTreeSet<PathBuf>,
}

impl FileState {
	pub(crate) const fn is_executable(&self) -> bool {
		self.mode & EXECUTABLE != 0
	}

	fn of(path: &Path, metadata: &Metadata) -> io::Result<Self> {
		let (kind, content) = if metadata.is_symlink() {
			(
				FileKind::Link,
				fs::read_link(path)?.into_os_string().into_vec(),
			)
		} else if metadata.is_dir() {
			(FileKind::Folder, Vec::new())
		} else {
			(FileKind::File, fs::read(path)?)
		};
		Ok(Self {
			content,
			inode: metadata.ino(),
			kind,
			mode: metadata.mode() & MODE,
			time: i128::from(metadata.mtime())
				.saturating_mul(NANOSECOND)
				.saturating_add(i128::from(metadata.mtime_nsec())),
		})
	}

	pub(crate) fn read(path: &Path) -> Attempt<Option<Self>> {
		match path
			.symlink_metadata()
			.and_then(|metadata| Self::of(path, &metadata))
		{
			Ok(state) => Ok(Some(state)),
			Err(error)
				if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
			{
				Ok(None)
			}
			Err(error) => Err(error).at("read", path),
		}
	}

	pub(crate) fn same_content(&self, other: &Self) -> bool {
		self.kind == other.kind
			&& self.content == other.content
			&& (self.kind != FileKind::File || self.is_executable() == other.is_executable())
	}

	pub(crate) fn write(&self, path: &Path) -> Attempt<()> {
		if let Some(parent) = path.parent() {
			fs::create_dir_all(parent).at("make", parent)?;
		}
		remove(path)?;
		match self.kind {
			FileKind::File => {
				fs::write(path, &self.content).at("write", path)?;
				fs::set_permissions(path, Permissions::from_mode(self.mode))
					.at("change the mode of", path)
			}
			FileKind::Folder => fs::create_dir_all(path).at("make", path),
			FileKind::Link => symlink(OsStr::from_bytes(&self.content), path).at("link", path),
		}
	}
}

impl TreeState {
	pub(crate) fn of(
		git: &Git<'_>,
		tracked: Vec<PathBuf>,
		untracked: Vec<PathBuf>,
		ignored_list: &[PathBuf],
	) -> Attempt<Self> {
		let read_list: Vec<PathBuf> = tracked
			.iter()
			.cloned()
			.chain(untracked)
			.chain(ignored_list.iter().cloned())
			.collect();
		Ok(Self {
			file_map: file_map(&git.place.repository(), read_list)?,
			tracked_set: tracked.into_iter().collect(),
		})
	}

	pub(crate) fn read(git: &Git<'_>, ignored_list: &[PathBuf]) -> Attempt<Self> {
		let tracked = git.path_list(&["ls-files", "-z", "--cached"])?;
		let untracked = git.path_list(&["ls-files", "-z", "--others", "--exclude-standard"])?;
		Self::of(git, tracked, untracked, ignored_list)
	}

	pub(crate) fn staged(git: &Git<'_>, ignored_list: &[PathBuf]) -> Attempt<Self> {
		let folder = git.place.root.join("staged");
		removed(&folder)?;
		fs::create_dir_all(&folder).at("make", &folder)?;
		let prefix = format!("--prefix={folder}/", folder = folder.display());
		git.run(&["checkout-index", "--all", "--force", &prefix])?;
		let tracked = git.path_list(&["ls-files", "-z", "--cached"])?;
		let mut found = file_map(&folder, tracked.clone())?;
		found.extend(file_map(&git.place.repository(), ignored_list.to_vec())?);
		removed(&folder)?;
		Ok(Self {
			file_map: found,
			tracked_set: tracked.into_iter().collect(),
		})
	}
}

fn file_map(base: &Path, path_list: Vec<PathBuf>) -> Attempt<BTreeMap<PathBuf, FileState>> {
	path_list
		.into_iter()
		.filter_map(|path| {
			FileState::read(&base.join(&path))
				.map(|found| found.map(|state| (path, state)))
				.transpose()
		})
		.collect()
}

pub(crate) fn remove(path: &Path) -> Attempt<()> {
	match path.symlink_metadata() {
		Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path).at("remove", path),
		Ok(_) => fs::remove_file(path).at("remove", path),
		Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
			Ok(())
		}
		Err(error) => Err(error).at("read", path),
	}
}
