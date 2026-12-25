use std::collections::BTreeSet;
use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Component, Path, PathBuf};

use once::ContentHash;

use crate::listing::listing;
use crate::never_input::is_in_store;
use crate::stamp::Stamp;
use crate::state::{Fingerprint, State};
use crate::stored_path::StoredPath;
use crate::way::{Way, WayTable};
use crate::{Access, Place};

const EXECUTE_BIT_SET: u32 = 0o111;

#[derive(Debug)]
pub(crate) struct Survey<'place> {
	place: &'place Place<'place>,
	real_root: PathBuf,
	way_table: WayTable,
}

impl<'place> Survey<'place> {
	pub(crate) fn absolute(&self, stored: &Path) -> PathBuf {
		if stored.as_os_str().is_empty() {
			self.place.root.to_path_buf()
		} else {
			self.place.root.join(stored)
		}
	}

	fn content(&self, stored: &Path, absolute: &Path) -> io::Result<String> {
		let known = if stored.is_relative() && !absolute.is_symlink() {
			(self.place.tracked)(stored)
		} else {
			None
		};
		if let Some(id) = known {
			return Ok(id);
		}
		File::open(absolute)
			.and_then(ContentHash::of_reader)
			.map(|hash| hash.to_string())
	}

	pub(crate) fn entry(&mut self, absolute: &Path) -> Way {
		self.way_table.entry(absolute)
	}

	pub(crate) fn fingerprint(
		&mut self,
		stored: &Path,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<Fingerprint> {
		let absolute = self.absolute(stored);
		let metadata = match fs::symlink_metadata(&absolute) {
			Ok(metadata) => metadata,
			Err(error) => return Ok(Fingerprint::new(access, unreachable_state(&error))),
		};
		let is_link = metadata.is_symlink();
		if let Some(target) = self.store_target(stored, &absolute, is_link) {
			return Ok(Fingerprint::new(access, State::Store(StoredPath(target))));
		}
		if !is_link {
			return self
				.state(stored, access, own_set, &metadata)
				.map(|state| Fingerprint::new(access, state));
		}
		let state = match fs::metadata(&absolute) {
			Ok(followed) => self.state(stored, access.through_link(), own_set, &followed)?,
			Err(error) => unreachable_state(&error),
		};
		Ok(Fingerprint {
			access,
			link: fs::read_link(&absolute).ok(),
			state,
		})
	}

	pub(crate) fn is_ignored(&self, stored: &Path) -> bool {
		(self.place.ignored)(&self.absolute(stored))
	}

	fn listing_state(
		&mut self,
		stored: &Path,
		absolute: &Path,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<State> {
		let real_folder = self.real_folder(absolute);
		let real_stored = self.stored(&real_folder);
		let counts = |name: &Path| {
			let real_name = real_stored.join(name);
			!own_set.contains(&real_name)
				&& !self.is_ignored(&stored.join(name))
				&& !self.is_ignored(&real_name)
		};
		listing(absolute, counts).map_or_else(
			|error| refused_or(absolute, &error),
			|hash| Ok(State::Listing(hash)),
		)
	}

	pub(crate) fn new(place: &'place Place<'place>) -> Self {
		Self {
			place,
			real_root: fs::canonicalize(place.root).unwrap_or_else(|_| place.root.to_path_buf()),
			way_table: WayTable::default(),
		}
	}

	pub(crate) fn real_folder(&mut self, folder: &Path) -> PathBuf {
		self.way_table.through_folder(folder).end
	}

	pub(crate) fn real_root(&self) -> &Path {
		&self.real_root
	}

	fn state(
		&mut self,
		stored: &Path,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
		metadata: &Metadata,
	) -> io::Result<State> {
		let absolute = self.absolute(stored);
		if metadata.is_dir() {
			return match access {
				Access::Absent | Access::List => self.listing_state(stored, &absolute, own_set),
				Access::Read => Ok(State::Folder),
				Access::Stat => looked_at(&absolute, fs::read_dir(&absolute), State::Folder),
			};
		}
		if !metadata.is_file() {
			return Ok(State::Special);
		}
		let is_program = metadata.permissions().mode() & EXECUTE_BIT_SET != 0;
		if stored.is_absolute() && access == Access::Stat {
			let stamp = Stamp::of(metadata);
			let state = if is_program {
				State::Program(stamp)
			} else {
				State::File(stamp)
			};
			return looked_at(&absolute, File::open(&absolute), state);
		}
		match self.content(stored, &absolute) {
			Ok(id) if is_program => Ok(State::ProgramContent(id)),
			Ok(id) => Ok(State::Content(id)),
			Err(error) => refused_or(&absolute, &error),
		}
	}

	fn store_target(&mut self, stored: &Path, absolute: &Path, is_link: bool) -> Option<PathBuf> {
		let target = if is_link {
			fs::canonicalize(absolute).ok()
		} else {
			stored.is_absolute().then(|| self.entry(absolute).end)
		};
		target.filter(|path| is_in_store(path))
	}

	pub(crate) fn stored(&self, absolute: &Path) -> PathBuf {
		absolute
			.strip_prefix(self.place.root)
			.or_else(|_| absolute.strip_prefix(&self.real_root))
			.ok()
			.filter(|inside| !leaves_its_start(inside))
			.unwrap_or(absolute)
			.to_path_buf()
	}

	pub(crate) fn way(&mut self, absolute: &Path) -> Way {
		self.way_table.through(absolute)
	}
}

fn is_missing(error: &io::Error) -> bool {
	matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound)
}

fn leaves_its_start(relative: &Path) -> bool {
	relative
		.components()
		.try_fold(0_usize, |depth, component| match component {
			Component::ParentDir => depth.checked_sub(1),
			Component::Normal(_) => depth.checked_add(1),
			Component::CurDir | Component::Prefix(_) | Component::RootDir => Some(depth),
		})
		.is_none()
}

fn looked_at<Opened>(path: &Path, opened: io::Result<Opened>, state: State) -> io::Result<State> {
	opened.map_or_else(|error| refused_or(path, &error), |_| Ok(state))
}

pub(crate) fn named_error(path: &Path, error: &io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("{path}: {error}", path = path.display()),
	)
}

fn refused_or(path: &Path, error: &io::Error) -> io::Result<State> {
	if is_missing(error) {
		Ok(State::Absent)
	} else if error.kind() == ErrorKind::PermissionDenied {
		Ok(State::Refused)
	} else {
		Err(named_error(path, error))
	}
}

fn unreachable_state(error: &io::Error) -> State {
	if is_missing(error) {
		State::Absent
	} else {
		State::Refused
	}
}
