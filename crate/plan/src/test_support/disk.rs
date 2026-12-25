use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub(crate) struct Disk {
	pub root: PathBuf,
}

impl Disk {
	pub(crate) fn link(&self, name: &str, target: &str) {
		let _: Option<()> = fs::remove_file(self.path(name)).ok();
		symlink(target, self.path(name)).unwrap();
	}

	pub(crate) fn mode(&self, name: &str, mode: u32) {
		fs::set_permissions(self.path(name), Permissions::from_mode(mode)).unwrap();
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.root.join(name)
	}

	pub(crate) fn remove(&self, name: &str) {
		fs::remove_file(self.path(name)).unwrap();
	}

	pub(crate) fn rename(&self, from: &str, to: &str) {
		fs::rename(self.path(from), self.path(to)).unwrap();
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		self.write_byte_list(name.as_bytes(), text.as_bytes());
	}

	pub(crate) fn write_byte_list(&self, name: &[u8], content: &[u8]) {
		let path = self.root.join(Path::new(OsStr::from_bytes(name)));
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}
}
