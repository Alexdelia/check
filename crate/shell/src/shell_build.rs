use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;

use capture::{Capture, Captured};

use crate::attempt::{Arrival, Turn};
use crate::build_failure::BuildFailure;
use crate::cached_env::cached_env;
use crate::caller_env::{SEARCH_PATH, caller_env, missing_program};
use crate::develop::{develop_call, handed_env};
use crate::key_file::KeyFile;
use crate::known_path::known_path_list;
use crate::older_key::remove_older_key;
use crate::printed_env::printed_env;
use crate::shell_change::shell_change;
use crate::stored_env::StoredEnv;
use crate::work_folder::WorkFolder;
use crate::{ShellEnv, ShellError, ShellRequest};

const FLAKE_FILE: &str = "flake.nix";

#[derive(Clone, Copy)]
pub(crate) struct ShellBuild<'build> {
	pub caller: &'build dyn Fn(&str) -> Option<OsString>,
	pub capture: &'build dyn Capture,
	pub current_key: &'build dyn Fn(&Path) -> Option<String>,
	pub request: &'build ShellRequest<'build>,
	pub store: &'build Path,
}

impl ShellBuild<'_> {
	fn captured(
		&self,
		work: &WorkFolder,
		handed: &BTreeMap<OsString, OsString>,
	) -> Result<Captured, ShellError> {
		let search_path = handed
			.get(OsStr::new(SEARCH_PATH))
			.map_or_default(OsString::as_os_str);
		if let Some(missing) = missing_program(search_path) {
			return Err(ShellError::new(&format!("`{missing}` is not on the PATH")));
		}
		self.capture
			.run_long(&develop_call(self.request, work, handed))
			.map(|captured| work.captured(captured))
			.map_err(|error| ShellError::new(&format!("cannot run `nix`: {error}")))
	}

	fn developed_env(&self) -> Result<StoredEnv, BuildFailure> {
		let request = self.request;
		let work = WorkFolder::create(request)
			.map_err(|error| ShellError::at(&KeyFile::of(request).temporary(), error))?;
		let handed = handed_env(
			request,
			&work,
			self.caller,
			caller_env(self.caller, self.store),
		);
		let captured = self.captured(&work, &handed)?;
		if !self.is_current() {
			return Err(ShellError::new(
				"the definition of the dev shell changed while the shell was built",
			)
			.into());
		}
		let shell = captured
			.passed()
			.then(|| fs::read(work.environment()).ok())
			.flatten()
			.map(|printed| printed_env(&printed))
			.ok_or_else(|| {
				let is_shell_started = KeyFile::of(request).has_profile();
				BuildFailure {
					error: ShellError::failed(&captured, is_shell_started, request.root),
					is_of_definition: captured.code.is_some(),
				}
			})?;
		let git = work.git_folder(request.root);
		let known_list = known_path_list(
			request.root,
			&git,
			&work.hook_list(),
			&work.temporary_list(&shell),
		);
		let change = shell_change(&shell, &handed);
		Ok(StoredEnv::of(
			&change,
			request,
			&git,
			&known_list,
			self.store,
		))
	}

	pub(crate) fn env(&self) -> Result<ShellEnv, ShellError> {
		let request = self.request;
		if !request.root.join(FLAKE_FILE).exists() {
			return Err(ShellError::at(request.root, "no flake.nix here"));
		}
		fs::create_dir_all(request.directory)
			.map_err(|error| ShellError::at(request.directory, error))?;
		let turn = self.turn()?;
		if let Some(env) = cached_env(request) {
			return Ok(env);
		}
		if let Some(error) = turn.shared_failure() {
			return Err(error);
		}
		turn.begin();
		let built = self.fresh_env();
		turn.end(built.as_ref().err());
		built.map_err(|failure| failure.error)
	}

	fn fresh_env(&self) -> Result<ShellEnv, BuildFailure> {
		let file = KeyFile::of(self.request);
		file.remove_unfinished();
		file.remove_temporary();
		let kept = self.developed_env().and_then(|stored| self.kept(&stored));
		file.remove_temporary();
		if kept.is_ok() {
			remove_older_key(self.request);
		} else {
			file.remove_unfinished();
		}
		kept
	}

	fn is_current(&self) -> bool {
		(self.current_key)(self.request.root).as_deref() == Some(self.request.key)
	}

	fn kept(&self, stored: &StoredEnv) -> Result<ShellEnv, BuildFailure> {
		stored
			.write(self.request)
			.map_err(|error| ShellError::at(&KeyFile::of(self.request).environment(), error))?;
		Ok(stored.env(self.request))
	}

	fn turn(&self) -> Result<Turn<'_>, ShellError> {
		Arrival::new(self.request)
			.and_then(Arrival::turn)
			.map_err(|error| ShellError::at(&KeyFile::of(self.request).lock(), error))
	}
}
