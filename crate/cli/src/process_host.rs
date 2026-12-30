use std::env::{temp_dir, vars_os};
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};

use app::{Context, Exit};
use capture::{Capture, System};
use environment::Caller;
use ui::prose;
use ui::resource::env_name;
use workspace::CacheFolder;

use crate::cache_place::{CACHE_VARIABLE, cache_place, nowhere};
use crate::failure::Failure;
use crate::snapshot_place::{snapshot_root_list, verify_snapshot};

const WRAPPED_PROGRAM: &str = ".check-wrapped";
const PROGRAM: &str = "check";
const SYSTEM: System = System;

pub(crate) struct ProcessHost {
	pub caller: Caller,
	pub capture: &'static dyn Capture,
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
			},
			capture: &SYSTEM,
			running: None,
			snapshot_root_list: Vec::new(),
			temporary: temp_dir(),
		}
	}

	pub(crate) fn installed_program(&self) -> Result<PathBuf, Failure> {
		self.running
			.as_deref()
			.map(unwrapped)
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
		Ok(Self {
			running: (context.binary)().ok(),
			snapshot_root_list: snapshot_root_list(&temporary, context.env.uid),
			temporary,
			..Self::found_in(directory.clone())
		})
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
