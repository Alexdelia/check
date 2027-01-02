use std::ffi::{CStr, CString, OsStr};
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use rustix::fs::{
	AtFlags, CWD, Dir, FileType, Mode, OFlags, chmodat, mkdirat, openat, statat, unlinkat,
};
use rustix::io::Errno;

const HELD: OFlags = OFlags::CLOEXEC
	.union(OFlags::DIRECTORY)
	.union(OFlags::NOFOLLOW);
const ITSELF_LIST: [&[u8]; 2] = [b".", b".."];

#[derive(Debug)]
pub(crate) struct HeldFolder(OwnedFd);

impl HeldFolder {
	fn empty(&self) -> io::Result<()> {
		for name in self.name_list()? {
			match unlinkat(&self.0, &name, AtFlags::empty()) {
				Err(Errno::ISDIR) => self.remove_inner(&name)?,
				Ok(()) | Err(Errno::NOENT) => {}
				Err(error) => return Err(named(&name, &error.into())),
			}
		}
		Ok(())
	}

	pub(crate) fn make_empty(&self, name: &str) -> io::Result<()> {
		match opened(&self.0, name) {
			Ok(inner) => return Self(inner).empty(),
			Err(Errno::NOENT) => {}
			Err(Errno::NOTDIR) => unlinkat(&self.0, name, AtFlags::empty())?,
			Err(error) => return Err(error.into()),
		}
		Ok(mkdirat(&self.0, name, Mode::RWXU)?)
	}

	fn name_list(&self) -> io::Result<Vec<CString>> {
		let mut name_list = Vec::new();
		for entry in Dir::read_from(&self.0)? {
			let found = entry?;
			if !ITSELF_LIST.contains(&found.file_name().to_bytes()) {
				name_list.push(found.file_name().to_owned());
			}
		}
		Ok(name_list)
	}

	pub(crate) fn of(path: &Path) -> io::Result<Self> {
		Ok(opened(CWD, path).map(Self)?)
	}

	fn remove_inner(&self, name: &CStr) -> io::Result<()> {
		let inner = opened(&self.0, name).map_err(|error| named(name, &error.into()))?;
		Self(inner).empty().map_err(|error| beneath(name, &error))?;
		unlinkat(&self.0, name, AtFlags::REMOVEDIR).map_err(|error| named(name, &error.into()))
	}
}

fn beneath(name: &CStr, error: &io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("{name}/{error}", name = shown(name).display()),
	)
}

fn named(name: &CStr, error: &io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("{name}: {error}", name = shown(name).display()),
	)
}

fn opened(folder: impl AsFd, name: impl rustix::path::Arg + Copy) -> Result<OwnedFd, Errno> {
	let found = statat(&folder, name, AtFlags::SYMLINK_NOFOLLOW)?;
	if FileType::from_raw_mode(found.st_mode) != FileType::Directory {
		return Err(Errno::NOTDIR);
	}
	if !Mode::from_raw_mode(found.st_mode).contains(Mode::RWXU) {
		chmodat(&folder, name, Mode::RWXU, AtFlags::empty())?;
	}
	openat(&folder, name, HELD, Mode::empty())
}

fn shown(name: &CStr) -> &OsStr {
	OsStr::from_bytes(name.to_bytes())
}
