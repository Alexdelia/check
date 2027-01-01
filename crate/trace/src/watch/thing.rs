use rustix::fs::{Access, AtFlags, CWD, FileType, Mode, Statx, StatxFlags, accessat, statx};
use rustix::io::Errno;
use rustix::process::geteuid;
use tree::Stamp;

use crate::byte_path::{is_absolute, path_buf};
use crate::watch::right::has_own_rights;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Thing {
	pub group: u32,
	pub kind: FileType,
	pub mode: Mode,
	pub owner: u32,
	pub real: Option<Vec<u8>>,
	pub stamp: Stamp,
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
			kind: FileType::from_raw_mode(mode),
			mode: Mode::from_raw_mode(mode),
			owner: found.stx_uid,
			real: Some(real).filter(|name| found.stx_nlink > 0 && is_absolute(name)),
			stamp: Stamp::of_statx(found),
		}
	}

	pub(crate) fn seen(&self) -> Option<(Vec<u8>, Stamp)> {
		self.real.clone().map(|real| (real, self.stamp))
	}
}

pub(crate) fn is_missing(path: Vec<u8>, follows: bool) -> bool {
	let flag = if follows {
		AtFlags::NO_AUTOMOUNT
	} else {
		AtFlags::NO_AUTOMOUNT | AtFlags::SYMLINK_NOFOLLOW
	};
	let found = statx(CWD, path_buf(path), flag, StatxFlags::TYPE);
	matches!(found, Err(Errno::NOENT | Errno::NOTDIR))
}

pub(crate) fn followed_stamp_at(path: &[u8]) -> Option<Stamp> {
	stamp_with(path, AtFlags::NO_AUTOMOUNT)
}

pub(crate) fn stamp_at(path: &[u8]) -> Option<Stamp> {
	stamp_with(path, AtFlags::SYMLINK_NOFOLLOW | AtFlags::NO_AUTOMOUNT)
}

fn stamp_with(path: &[u8], flag: AtFlags) -> Option<Stamp> {
	statx(CWD, path_buf(path.to_vec()), flag, StatxFlags::BASIC_STATS)
		.ok()
		.map(|found| Stamp::of_statx(&found))
}
