use rustix::fs::{Access, AtFlags, CWD, FileType, Mode, Statx, StatxFlags, accessat, statx};
use rustix::io::Errno;
use rustix::process::geteuid;

use crate::byte_path::{is_absolute, path_buf};
use crate::watch::right::has_own_rights;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Identity {
	changed_at: (i64, u32),
	device: (u32, u32),
	length: u64,
	mode: u16,
	number: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Thing {
	pub group: u32,
	pub identity: Identity,
	pub kind: FileType,
	pub mode: Mode,
	pub owner: u32,
	pub real: Option<Vec<u8>>,
}

impl Identity {
	pub(crate) fn at(path: &[u8]) -> Option<Self> {
		statx(
			CWD,
			path_buf(path.to_vec()),
			AtFlags::SYMLINK_NOFOLLOW | AtFlags::NO_AUTOMOUNT,
			StatxFlags::BASIC_STATS,
		)
		.ok()
		.map(|found| Self::of(&found))
	}

	pub(crate) fn is_same_file(&self, other: &Self) -> bool {
		self.device == other.device && self.number == other.number
	}

	const fn of(found: &Statx) -> Self {
		Self {
			changed_at: (found.stx_ctime.tv_sec, found.stx_ctime.tv_nsec),
			device: (found.stx_dev_major, found.stx_dev_minor),
			length: found.stx_size,
			mode: found.stx_mode,
			number: found.stx_ino,
		}
	}
}

impl Thing {
	pub(crate) fn is_folder(&self) -> bool {
		self.kind == FileType::Directory
	}

	fn is_refused(&self, access: Access, thread: u32) -> bool {
		let Some(real) = self.real.clone() else {
			return false;
		};
		let answer = accessat(CWD, path_buf(real), access, AtFlags::EACCESS);
		matches!(answer, Err(Errno::ACCESS | Errno::PERM | Errno::ROFS)) && has_own_rights(thread)
	}

	pub(crate) fn may_be_read(&self, thread: u32) -> bool {
		let right = if self.owner == geteuid().as_raw() {
			Mode::RUSR
		} else {
			Mode::RGRP | Mode::ROTH
		};
		self.mode.contains(right) || !self.is_refused(Access::READ_OK, thread)
	}

	pub(crate) fn may_be_written(&self, thread: u32) -> bool {
		!self.is_refused(Access::WRITE_OK, thread)
	}

	pub(crate) fn of(found: &Statx, real: Vec<u8>) -> Self {
		let mode = u32::from(found.stx_mode);
		Self {
			group: found.stx_gid,
			identity: Identity::of(found),
			kind: FileType::from_raw_mode(mode),
			mode: Mode::from_raw_mode(mode),
			owner: found.stx_uid,
			real: Some(real).filter(|name| found.stx_nlink > 0 && is_absolute(name)),
		}
	}
}
