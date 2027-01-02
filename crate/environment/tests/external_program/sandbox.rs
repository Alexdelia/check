use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use capture::{Call, Capture as _, Captured, System};
use environment::{Caller, CheckEnvironment, EnvironmentSource, Place};
use jiff::Timestamp;
use once::Store;
use setting::{
	CacheRule, Check, DirectoryRule, FileRule, Kind, LeftOut, PartialExclude, Promise, Stage,
	ToolCommand, UnitRule,
};
use shell::ShellEnv;
use tempfile::TempDir;

const LONG_AFTER: i64 = 4_102_444_800;

pub(crate) struct Sandbox {
	pub caller: Caller,
	pub folder: TempDir,
	pub now: Timestamp,
	pub root: PathBuf,
	pub shell: Option<ShellEnv>,
}

impl Sandbox {
	pub(crate) fn environment(&self, check: &Check) -> CheckEnvironment {
		EnvironmentSource {
			caller: &self.caller,
			capture: &System,
			is_tracked: &|_| false,
			now: self.now,
			root: &self.root,
			shell: self.shell.as_ref(),
			store: &Store::open(&self.path("cache")),
		}
		.environment(check)
		.unwrap()
	}

	pub(crate) fn link(&self, name: &str, target: impl AsRef<Path>) {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		symlink(target, path).unwrap();
	}

	pub(crate) fn new() -> Self {
		let folder = TempDir::new_in(fs::canonicalize(env::temp_dir()).unwrap()).unwrap();
		let root = folder.path().join("root");
		let sandbox = Self {
			caller: Caller {
				directory: root.clone(),
				variable_map: BTreeMap::from([(
					OsString::from("HOME"),
					folder.path().join("home").into_os_string(),
				)]),
				..Caller::default()
			},
			folder,
			now: Timestamp::from_second(LONG_AFTER).unwrap(),
			root,
			shell: None,
		};
		for name in [
			"home",
			"root",
			"bin",
			"private/home",
			"private/link",
			"private/tmp",
		] {
			fs::create_dir_all(sandbox.path(name)).unwrap();
		}
		sandbox
	}

	pub(crate) fn part(&self, check: &Check, name: &str) -> String {
		self.environment(check).part_map[name].clone()
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	pub(crate) fn run(&self, check: &Check, argv: &[&str]) -> Captured {
		let environment = self.environment(check);
		let link = self.path("private/link");
		for program in &environment.link_list {
			symlink(program, link.join(program.file_name().unwrap())).unwrap();
		}
		let place = Place {
			home: &self.path("private/home"),
			link: &link,
			root: &self.root,
			temporary: &self.path("private/tmp"),
		};
		let call = environment.variable_list(&place).into_iter().fold(
			Call::new(real_program("env"), &self.root)
				.argument_list(argv.iter().copied())
				.env_clear(),
			|call, (name, value)| call.env(name, value),
		);
		System.run(&call).unwrap()
	}

	pub(crate) fn script(&self, name: &str, text: &str) -> PathBuf {
		let path = self.write(
			name,
			&format!("#!{bash}\n{text}\n", bash = real_program("bash").display()),
		);
		fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();
		path
	}

	pub(crate) fn search_in(&mut self, entry_list: &[&OsStr]) {
		self.set("PATH", entry_list.join(OsStr::new(":")));
	}

	pub(crate) fn set(&mut self, name: &str, value: impl AsRef<OsStr>) {
		drop(
			self.caller
				.variable_map
				.insert(name.into(), value.as_ref().to_owned()),
		);
	}

	pub(crate) fn write(&self, name: &str, text: &str) -> PathBuf {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(&path, text).unwrap();
		path
	}
}

pub(crate) fn command(argv: &[&str]) -> Check {
	Check {
		after_list: Vec::new(),
		cache: CacheRule::Content,
		counted: None,
		description: None,
		directory: PathBuf::new(),
		env_map: BTreeMap::new(),
		exclude_list: Vec::new(),
		file: FileRule::default(),
		folder_set: BTreeSet::new(),
		glob_list: Vec::new(),
		hint: None,
		input: None,
		is_slot_fixed: false,
		kind: Kind::Command(ToolCommand {
			argv: argv.iter().map(|argument| (*argument).to_owned()).collect(),
			..ToolCommand::default()
		}),
		lane: None,
		left_out: LeftOut::default(),
		name: "sample".to_owned(),
		network: false,
		own_exclude: PartialExclude::default(),
		pass_env_list: Vec::new(),
		preset: None,
		promise: Promise::Absent,
		recorded: false,
		slot: None,
		stage: Stage::Push,
		start: DirectoryRule::Root,
		timeout: None,
		unit: UnitRule::Project,
	}
}

pub(crate) fn real_program(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").unwrap())
		.map(|folder| folder.join(name))
		.find(|path| path.is_file())
		.unwrap()
}

pub(crate) fn real_search_path() -> OsString {
	env::var_os("PATH").unwrap()
}
