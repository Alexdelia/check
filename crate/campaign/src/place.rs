use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::Call;

use crate::trouble::{Attempt, OnDisk as _};

const DROPPED_START_LIST: [&str; 9] = [
	"CAMPAIGN_",
	"CARGO_MANIFEST",
	"CARGO_PKG_",
	"CARGO_TARGET_DIR",
	"CHECK_",
	"GIT_",
	"LLVM_PROFILE_FILE",
	"NEXTEST",
	"XDG_",
];
const AUTHOR_LIST: [(&str, &str); 6] = [
	("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z"),
	("GIT_AUTHOR_EMAIL", "campaign@example.invalid"),
	("GIT_AUTHOR_NAME", "campaign"),
	("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z"),
	("GIT_COMMITTER_EMAIL", "campaign@example.invalid"),
	("GIT_COMMITTER_NAME", "campaign"),
];
const FIXED_LIST: [(&str, &str); 2] = [("GIT_CONFIG_NOSYSTEM", "1"), ("GIT_TERMINAL_PROMPT", "0")];
const HOME_MARK: &str = concat!("{", "home}");
const PATH_MARK: &str = concat!("{", "path}");
const READY_FILE: &str = "ready";
const ROOT_MARK: &str = concat!("{", "root}");

pub(crate) type EnvironmentMap = BTreeMap<OsString, OsString>;

#[derive(Clone, Debug)]
pub(crate) struct Place {
	pub environment: EnvironmentMap,
	pub root: PathBuf,
}

impl Place {
	pub(crate) fn call<P>(&self, program: P) -> Call
	where
		P: Into<OsString>,
	{
		self.call_in(program, &self.repository())
	}

	fn call_in<P>(&self, program: P, folder: &Path) -> Call
	where
		P: Into<OsString>,
	{
		self.environment.iter().fold(
			Call::new(program, folder).env_clear(),
			|call, (name, value)| call.env(name, value),
		)
	}

	pub(crate) fn command(&self, argv: &[String]) -> Call {
		let mut word_list = argv.iter();
		self.call(word_list.next().map_or("", String::as_str))
			.argument_list(word_list)
	}

	pub(crate) fn git(&self) -> Call {
		self.git_in(&self.repository())
	}

	pub(crate) fn git_in(&self, folder: &Path) -> Call {
		let bare = self.call_in("git", folder).argument_list([
			"--no-optional-locks",
			"-c",
			"core.hooksPath=/dev/null",
			"-c",
			"gc.auto=0",
			"-c",
			"protocol.file.allow=always",
		]);
		AUTHOR_LIST
			.iter()
			.fold(bare, |call, (name, value)| call.env(name, value))
	}

	pub(crate) fn home(&self) -> PathBuf {
		self.root.join("home")
	}

	pub(crate) fn is_ready(&self) -> bool {
		self.root.join(READY_FILE).is_file()
	}

	pub(crate) fn mark_ready(&self) -> Attempt<()> {
		let path = self.root.join(READY_FILE);
		fs::write(&path, "").at("write", &path)
	}

	pub(crate) fn new(
		root: PathBuf,
		inherited: &EnvironmentMap,
		added: &BTreeMap<String, String>,
		program_folder_list: &[PathBuf],
	) -> Self {
		let mut environment: EnvironmentMap = inherited
			.iter()
			.filter(|(name, _)| !is_dropped(name))
			.chain(&fixed_environment())
			.map(|(name, value)| (name.clone(), value.clone()))
			.collect();
		let home = root.join("home");
		let search_path = environment
			.get(OsStr::new("PATH"))
			.map_or_default(|known| known.to_string_lossy().into_owned());
		environment.extend(added.iter().map(|(name, value)| {
			let filled = value
				.replace(HOME_MARK, &home.to_string_lossy())
				.replace(PATH_MARK, &search_path)
				.replace(ROOT_MARK, &root.join("repo").to_string_lossy());
			(name.into(), filled.into())
		}));
		let known = environment
			.get(OsStr::new("PATH"))
			.cloned()
			.unwrap_or_default();
		let path = program_folder_list
			.iter()
			.map(|folder| folder.as_os_str())
			.chain([known.as_os_str()])
			.collect::<Vec<_>>()
			.join(OsStr::new(":"));
		environment.extend([
			("HOME".into(), home.into_os_string()),
			("PATH".into(), path),
			("TMPDIR".into(), root.join("tmp").into_os_string()),
		]);
		Self { environment, root }
	}

	pub(crate) fn prepared(&self) -> Attempt<()> {
		["home", "tmp"]
			.map(|name| self.root.join(name))
			.iter()
			.try_for_each(|folder| fs::create_dir_all(folder).at("make", folder))
	}

	pub(crate) fn repository(&self) -> PathBuf {
		self.root.join("repo")
	}
}

fn fixed_environment() -> EnvironmentMap {
	FIXED_LIST
		.iter()
		.map(|(name, value)| (OsString::from(name), OsString::from(value)))
		.collect()
}

fn is_dropped(name: &OsStr) -> bool {
	DROPPED_START_LIST
		.iter()
		.any(|start| name.as_bytes().starts_with(start.as_bytes()))
}

pub(crate) fn removed(folder: &Path) -> Attempt<()> {
	if folder.symlink_metadata().is_err() {
		return Ok(());
	}
	fs::remove_dir_all(folder).at("remove", folder)
}
