use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use capture::test_support::ScriptedCapture;
use jiff::Timestamp;
use once::Store;
use setting::Check;
use shell::ShellEnv;
use tempfile::TempDir;

use crate::environment_build::EnvironmentBuild;
use crate::{Caller, CheckEnvironment, EnvironmentSource, Place};

const LONG_AFTER: i64 = 4_102_444_800;

pub(crate) struct Sandbox {
	pub caller: Caller,
	pub capture: ScriptedCapture,
	pub folder: TempDir,
	pub now: Timestamp,
	pub root: PathBuf,
	pub shell: Option<ShellEnv>,
}

impl Sandbox {
	pub(crate) fn environment(&self, check: &Check) -> CheckEnvironment {
		self.tried(check).unwrap()
	}

	pub(crate) fn link(&self, name: &str, target: impl AsRef<Path>) -> PathBuf {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		symlink(target, &path).unwrap();
		path
	}

	pub(crate) fn new() -> Self {
		let folder = TempDir::new_in(fs::canonicalize(env::temp_dir()).unwrap()).unwrap();
		let root = folder.path().join("work/one");
		let mut sandbox = Self {
			caller: Caller {
				directory: root.clone(),
				variable_map: BTreeMap::new(),
				..Caller::default()
			},
			capture: ScriptedCapture::default(),
			folder,
			now: Timestamp::from_second(LONG_AFTER).unwrap(),
			root,
			shell: None,
		};
		for name in ["work/one", "nix/store", "home", "bin"] {
			fs::create_dir_all(sandbox.path(name)).unwrap();
		}
		sandbox.set("HOME", sandbox.path("home"));
		sandbox.set("PATH", sandbox.path("bin"));
		sandbox
	}

	pub(crate) fn part(&self, check: &Check, name: &str) -> String {
		self.environment(check).part_map[name].clone()
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	pub(crate) fn program(&self, name: &str, text: &str) -> PathBuf {
		let path = self.write(name, text);
		fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();
		path
	}

	pub(crate) fn python(&self, name: &str) -> PathBuf {
		drop(self.write(&format!("{name}/pyvenv.cfg"), ""));
		drop(self.program(&format!("{name}/bin/python"), ""));
		self.path(name)
	}

	pub(crate) fn search_in(&mut self, name_list: &[&str]) {
		let entry_list: Vec<OsString> = name_list
			.iter()
			.map(|name| self.path(name).into_os_string())
			.collect();
		self.set("PATH", entry_list.join(OsStr::new(":")));
	}

	pub(crate) fn set(&mut self, name: impl Into<OsString>, value: impl Into<OsString>) {
		drop(self.caller.variable_map.insert(name.into(), value.into()));
	}

	pub(crate) fn shell_with(&mut self, name_list: &[&str], variable_list: &[(&str, &OsStr)]) {
		self.shell = Some(ShellEnv {
			path_list: name_list.iter().map(|name| self.path(name)).collect(),
			variable_map: variable_list
				.iter()
				.map(|&(name, value)| (name.into(), value.to_owned()))
				.collect(),
			..ShellEnv::default()
		});
	}

	pub(crate) fn source<'sandbox>(
		&'sandbox self,
		store: &'sandbox Store,
	) -> EnvironmentSource<'sandbox> {
		EnvironmentSource {
			caller: &self.caller,
			capture: &self.capture,
			is_tracked: &|_| false,
			now: self.now,
			root: &self.root,
			shell: self.shell.as_ref(),
			store,
		}
	}

	pub(crate) fn store(&self) -> Store {
		Store::open(&self.path("cache"))
	}

	pub(crate) fn tried(&self, check: &Check) -> io::Result<CheckEnvironment> {
		EnvironmentBuild {
			check,
			source: self.source(&self.store()),
			store_folder: &self.path("nix/store"),
		}
		.environment()
	}

	pub(crate) fn unset(&mut self, name: &str) {
		drop(self.caller.variable_map.remove(OsStr::new(name)));
	}

	pub(crate) fn variable_map(&self, check: &Check) -> BTreeMap<OsString, OsString> {
		self.variable_map_in(check, &self.root)
	}

	pub(crate) fn variable_map_in(
		&self,
		check: &Check,
		root: &Path,
	) -> BTreeMap<OsString, OsString> {
		self.environment(check)
			.variable_list(&Place {
				home: Path::new("/private/home"),
				link: Path::new("/private/link"),
				root,
				temporary: Path::new("/private/tmp"),
			})
			.into_iter()
			.collect()
	}

	pub(crate) fn write(&self, name: &str, text: &str) -> PathBuf {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(&path, text).unwrap();
		path
	}
}
