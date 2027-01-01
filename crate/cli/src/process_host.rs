use std::env::{temp_dir, vars_os};
use std::fmt::{self, Debug, Formatter};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use app::{Context, Exit};
use capture::{Capture, System};
use environment::{Caller, account_home};
use setting::ShellSetting;
use ui::prose;
use ui::resource::env_name;
use workspace::{
	CacheFolder, FoundSetting, Host, OpenError, OpenRequest, ProjectPlace, STORE_FOLDER,
	SettingFile, SettingRequest,
};

use crate::cache_place::{CACHE_VARIABLE, cache_place, nowhere};
use crate::failure::Failure;
use crate::snapshot_place::{snapshot_root_list, verify_snapshot};
use crate::stable_program::stable_program;

const ACCOUNT_LIST: &str = "/etc/passwd";
const CONFIG_VARIABLE: &str = "CHECK_CONFIG";
const HOME_VARIABLE: &str = "HOME";
const WRAPPED_PROGRAM: &str = ".check-wrapped";
const NO_COPY: &str = "other runs use every copy of the files";
const PROGRAM: &str = "check";
const SYSTEM: System = System;

pub(crate) struct ProcessHost {
	pub caller: Caller,
	pub capture: &'static dyn Capture,
	pub has_terminal: bool,
	pub running: Option<PathBuf>,
	pub snapshot_root_list: Vec<PathBuf>,
	pub temporary: PathBuf,
}

impl ProcessHost {
	pub(crate) fn cache(&self) -> Result<CacheFolder, Failure> {
		cache_place(self)?.ok_or_else(|| {
			Failure::usage("no folder for the cache: HOME is not set").with_help(prose!(
				"set {} to an absolute path",
				env_name(CACHE_VARIABLE)
			))
		})
	}

	pub(crate) fn cache_for_commit(&self) -> Result<CacheFolder, Failure> {
		let cache = self.cache_or_nowhere()?;
		verify_snapshot(&cache, &self.temporary)?;
		Ok(cache)
	}

	pub(crate) fn cache_or_nowhere(&self) -> Result<CacheFolder, Failure> {
		Ok(cache_place(self)?.unwrap_or_else(nowhere))
	}

	pub(crate) fn found_in(directory: PathBuf) -> Self {
		Self {
			caller: Caller {
				directory,
				variable_map: vars_os().collect(),
				..Caller::default()
			},
			capture: &SYSTEM,
			has_terminal: false,
			running: None,
			snapshot_root_list: Vec::new(),
			temporary: temp_dir(),
		}
	}

	pub(crate) fn found_setting(&self, request: &OpenRequest) -> Result<FoundSetting, Failure> {
		Ok(self.opened_setting(self.cache_or_nowhere()?, request)?)
	}

	pub(crate) fn installed_program(&self, known: Option<PathBuf>) -> Result<PathBuf, Failure> {
		self.running
			.as_deref()
			.map(|running| stable_program(&unwrapped(running), &self.caller.search_path(), known))
			.ok_or_else(|| Failure::new(Exit::OsError, "cannot tell where this program is"))
	}

	pub(crate) fn of(context: &Context<'_>) -> Result<Self, Failure> {
		let directory = context.env.cwd.as_ref().map_err(|error| {
			Failure::new(
				Exit::OsError,
				format!("cannot read the current directory: {error}"),
			)
		})?;
		let temporary = context.env.tmpdir.clone().unwrap_or_else(temp_dir);
		let terminal = context.stdio.terminal();
		let known = Self::found_in(directory.clone());
		Ok(Self {
			caller: Caller {
				account_home: known_account_home(&known.caller, context.env.uid),
				..known.caller
			},
			has_terminal: terminal.is_terminal || terminal.stderr_is_terminal,
			running: (context.binary)().ok(),
			snapshot_root_list: snapshot_root_list(&temporary, context.env.uid),
			temporary,
			..known
		})
	}

	pub(crate) fn opened_setting(
		&self,
		cache: CacheFolder,
		request: &OpenRequest,
	) -> Result<FoundSetting, OpenError> {
		let host = Host {
			cache,
			caller: &self.caller,
			capture: self.capture,
			has_terminal: self.has_terminal,
			notice: &|_| {},
			pause: &|| Err(io::Error::new(ErrorKind::TimedOut, NO_COPY)),
			running: self.running.clone(),
			shell_built_after: None,
			store: Path::new(STORE_FOLDER),
		};
		FoundSetting::opened(&host, request)
	}

	pub(crate) fn place(&self, setting: &SettingRequest) -> Result<ProjectPlace, Failure> {
		Ok(ProjectPlace::find(
			self.capture,
			&self.caller.directory,
			setting,
		)?)
	}

	pub(crate) fn setting_file(&self, request: &OpenRequest) -> Result<SettingFile, OpenError> {
		let directory = &self.caller.directory;
		let place = ProjectPlace::find(self.capture, directory, &request.setting)?;
		FoundSetting::file(&place, directory, request)
	}

	pub(crate) fn setting_request(&self, typed: Option<&Path>) -> SettingRequest {
		SettingRequest {
			is_hook: false,
			typed: typed.map(Path::to_path_buf),
			variable: self
				.caller
				.variable(CONFIG_VARIABLE)
				.filter(|value| !value.is_empty())
				.map(PathBuf::from),
		}
	}

	pub(crate) fn shell_setting(&self) -> ShellSetting {
		let request = self.worktree_request(None);
		self.place(&request.setting)
			.ok()
			.and_then(|place| FoundSetting::shell(&place, &self.caller.directory, &request).ok())
			.unwrap_or_default()
	}

	pub(crate) fn worktree_request(&self, typed: Option<&Path>) -> OpenRequest {
		OpenRequest {
			setting: self.setting_request(typed),
			..OpenRequest::default()
		}
	}
}

impl Debug for ProcessHost {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("ProcessHost")
			.field("caller", &self.caller)
			.field("running", &self.running)
			.finish_non_exhaustive()
	}
}

fn known_account_home(caller: &Caller, user: u32) -> Option<PathBuf> {
	let has_home = caller
		.variable(HOME_VARIABLE)
		.is_some_and(|home| Path::new(home).is_absolute());
	if has_home {
		return None;
	}
	account_home(&fs::read(ACCOUNT_LIST).ok()?, user)
}

pub(crate) fn unwrapped(running: &Path) -> PathBuf {
	if running
		.file_name()
		.is_some_and(|name| name == WRAPPED_PROGRAM)
	{
		running.with_file_name(PROGRAM)
	} else {
		running.to_path_buf()
	}
}
