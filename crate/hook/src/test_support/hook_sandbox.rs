use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{HOOK_DIRECTORY, unset_setting};
use crate::{HookAction, HookDirectory, HookEvent, HookState};

pub(crate) const NOTHING: [&str; 0] = [];
pub(crate) const PROGRAM: &str = "/store/check/bin/check";

pub(crate) struct HookSandbox {
	_root: TempDir,
	directory: HookDirectory,
}

impl HookSandbox {
	pub(crate) fn content(&self, name: &str) -> String {
		fs::read_to_string(self.path(name)).unwrap()
	}

	pub(crate) const fn directory(&self) -> &HookDirectory {
		&self.directory
	}

	pub(crate) fn install_action(&self, event: HookEvent) -> HookAction {
		self.directory
			.install(Path::new(PROGRAM), None)
			.unwrap()
			.into_iter()
			.find(|change| change.event == event)
			.unwrap()
			.action
	}

	pub(crate) fn mode(&self, name: &str) -> u32 {
		fs::metadata(self.path(name)).unwrap().permissions().mode() & 0o777
	}

	pub(crate) fn name_list(&self) -> Vec<String> {
		let mut name_list: Vec<String> = fs::read_dir(self.directory.path())
			.unwrap()
			.map(|entry| entry.unwrap().file_name().into_string().unwrap())
			.collect();
		name_list.sort();
		name_list
	}

	pub(crate) fn new() -> Self {
		let sandbox = Self::without_directory();
		fs::create_dir_all(sandbox.directory.path()).unwrap();
		sandbox
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.directory.path().join(name)
	}

	pub(crate) fn set_directory_mode(&self, mode: u32) {
		fs::set_permissions(self.directory.path(), Permissions::from_mode(mode)).unwrap();
	}

	pub(crate) fn state(&self, event: HookEvent) -> HookState {
		self.directory
			.status(Path::new(PROGRAM), None)
			.unwrap()
			.into_iter()
			.find(|status| status.event == event)
			.unwrap()
			.state
	}

	pub(crate) fn without_directory() -> Self {
		let root = TempDir::new().unwrap();
		let path = root.path().join("hooks");
		let capture =
			unset_setting().stdout(&HOOK_DIRECTORY, &format!("{path}\n", path = path.display()));
		Self {
			directory: HookDirectory::find(&capture, root.path()).unwrap(),
			_root: root,
		}
	}

	pub(crate) fn write(&self, name: &str, content: &str, mode: u32) {
		let path = self.path(name);
		fs::write(&path, content).unwrap();
		fs::set_permissions(&path, Permissions::from_mode(mode)).unwrap();
	}
}
