use std::io;
use std::os::fd::{AsFd, AsRawFd as _, OwnedFd};
use std::path::Path;

use rustix::fs::{
	AtFlags, CWD, FileType, Mode, OFlags, ResolveFlags, StatxFlags, openat, openat2, readlink,
	statx,
};
use rustix::io::Errno;

use crate::byte_path::{lexical, path_buf};
use crate::watch::door::{at_door, followed_to_a_door};
use crate::watch::thing::Thing;

const LOOK: OFlags = OFlags::PATH.union(OFlags::CLOEXEC);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Sight {
	Missing,
	NotFolder,
	Refused,
	There(Thing),
	TooLong,
}

impl Sight {
	fn of_error(error: Errno) -> io::Result<Self> {
		match error {
			Errno::ACCESS | Errno::LOOP | Errno::PERM => Ok(Self::Refused),
			Errno::NAMETOOLONG => Ok(Self::TooLong),
			Errno::NOENT => Ok(Self::Missing),
			Errno::NOTDIR => Ok(Self::NotFolder),
			other => Err(other.into()),
		}
	}

	pub(crate) fn real_folder(&self) -> Option<Vec<u8>> {
		self.thing().filter(|thing| thing.is_folder())?.real.clone()
	}

	pub(crate) const fn thing(&self) -> Option<&Thing> {
		match self {
			Self::There(thing) => Some(thing),
			Self::Missing | Self::NotFolder | Self::Refused | Self::TooLong => None,
		}
	}
}

fn behind_a_link(path: &[u8], follows: bool, thread: u32) -> io::Result<Sight> {
	let name = path_buf(path.to_vec());
	let found = openat2(
		CWD,
		&name,
		look_flag(follows),
		Mode::empty(),
		ResolveFlags::NO_MAGICLINKS,
	);
	match found {
		Ok(file) => named_by_the_kernel(&file),
		Err(Errno::LOOP | Errno::NOSYS | Errno::PERM) => {
			let door = followed_to_a_door(path.to_vec(), thread);
			through(&door.map_or(name, path_buf), follows)
		}
		Err(error) => Sight::of_error(error),
	}
}

pub(crate) fn inside(folder: &[u8], name: &[u8], follows: bool) -> io::Result<Sight> {
	let root = openat(CWD, path_buf(folder.to_vec()), LOOK, Mode::empty())?;
	openat2(
		root,
		path_buf(name.to_vec()),
		look_flag(follows),
		Mode::empty(),
		ResolveFlags::IN_ROOT,
	)
	.map_or_else(Sight::of_error, |file| named_by_the_kernel(&file))
}

const fn look_flag(follows: bool) -> OFlags {
	if follows {
		LOOK
	} else {
		LOOK.union(OFlags::NOFOLLOW)
	}
}

fn named_by_the_kernel(file: &OwnedFd) -> io::Result<Sight> {
	let own = format!("/proc/self/fd/{number}", number = file.as_raw_fd());
	let real = readlink(own, Vec::new())?;
	seen(file, real.into_bytes())
}

fn seen<File>(file: File, real: Vec<u8>) -> io::Result<Sight>
where
	File: AsFd,
{
	let found = statx(file, "", AtFlags::EMPTY_PATH, StatxFlags::BASIC_STATS)?;
	Ok(Sight::There(Thing::of(&found, real)))
}

pub(crate) fn sight(path: &[u8], follows: bool, thread: u32) -> io::Result<Sight> {
	let name = path_buf(path.to_vec());
	if at_door(path).is_some() {
		return through(&name, follows);
	}
	let found = openat2(
		CWD,
		&name,
		look_flag(false),
		Mode::empty(),
		ResolveFlags::NO_SYMLINKS,
	);
	match found {
		Ok(file) => {
			let real = lexical(path).into_os_string().into_encoded_bytes();
			let found_there = seen(&file, real)?;
			let is_link = found_there
				.thing()
				.is_some_and(|thing| thing.kind == FileType::Symlink);
			if follows && is_link {
				behind_a_link(path, follows, thread)
			} else {
				Ok(found_there)
			}
		}
		Err(Errno::LOOP | Errno::NOSYS | Errno::PERM) => behind_a_link(path, follows, thread),
		Err(error) => Sight::of_error(error),
	}
}

fn through(name: &Path, follows: bool) -> io::Result<Sight> {
	openat(CWD, name, look_flag(follows), Mode::empty())
		.map_or_else(Sight::of_error, |file| named_by_the_kernel(&file))
}
