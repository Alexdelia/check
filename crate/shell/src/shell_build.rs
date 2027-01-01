use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use capture::{Capture, Captured};
use finding::plain_text;

use crate::attempt::{Arrival, Turn};
use crate::build_failure::BuildFailure;
use crate::cached_env::cached_env;
use crate::caller_env::{SEARCH_PATH, missing_program};
use crate::command_change::command_change;
use crate::command_error::command_error;
use crate::flake_attribute::{absent_shell_error, flake_attribute, is_not_in_flake};
use crate::handed_env::handed_env;
use crate::key_file::KeyFile;
use crate::known_path::known_path_list;
use crate::older_key::remove_older_key;
use crate::printed_env::printed_env;
use crate::shell_call::ShellCall;
use crate::shell_change::shell_change;
use crate::shell_slot::ShellSlot;
use crate::stored_env::StoredEnv;
use crate::work_folder::WorkFolder;
use crate::{ShellEnv, ShellError, ShellOrigin, ShellRequest};

const COMMAND_SLOT: &str = "command";
const FLAKE_FILE: &str = "flake.nix";

#[derive(Clone, Copy)]
pub(crate) struct ShellBuild<'build> {
	pub caller: &'build dyn Fn(&str) -> Option<OsString>,
	pub capture: &'build dyn Capture,
	pub current_key: &'build dyn Fn(&Path) -> Option<String>,
	pub request: &'build ShellRequest<'build>,
	pub store: &'build Path,
}

struct Answer {
	said: String,
	stored: StoredEnv,
	tool_folder_list: Option<Vec<PathBuf>>,
}

impl ShellBuild<'_> {
	fn answer(&self) -> Result<Answer, BuildFailure> {
		let request = self.request;
		let work = WorkFolder::create(request)
			.map_err(|error| ShellError::at(&KeyFile::of(request).temporary(), error))?;
		let handed = handed_env(request, &work, self.caller, self.store);
		let captured = self.captured(&work, &handed)?;
		if !request.origin.is_command() && !self.is_current() {
			return Err(ShellError::new(
				"the definition of the dev shell changed while the shell was built",
			)
			.into());
		}
		let shell = captured
			.passed()
			.then(|| work.printed())
			.flatten()
			.map(|printed| printed_env(&printed))
			.ok_or_else(|| BuildFailure {
				error: self.failed(&captured),
				is_of_definition: captured.code.is_some(),
			})?;
		let git = work.git_folder(request.root);
		let known_list = known_path_list(
			request.root,
			&git,
			&work.hook_list(),
			&work.temporary_list(&shell),
		);
		let change = if request.origin.is_command() {
			command_change(&shell, &handed, request.given_list, request.root)
		} else {
			shell_change(&shell, &handed, request.given_list)
		};
		Ok(Answer {
			said: plain_text(captured.output_text().as_bytes()),
			stored: StoredEnv::of(&change, request, &git, &known_list, self.store),
			tool_folder_list: change.tool_folder_list,
		})
	}

	fn answer_with_profile(&self) -> Result<Answer, BuildFailure> {
		let file = KeyFile::of(self.request);
		file.remove_profile_name();
		let answer = self.answer();
		if answer.is_ok() {
			file.keep_profile();
		}
		if !file.is_kept() {
			file.remove_unfinished();
		}
		answer
	}

	fn asked_env(&self, slot_name: &str) -> Result<ShellEnv, ShellError> {
		let directory = self.request.directory;
		let slot = ShellSlot::free(directory, slot_name)
			.map_err(|error| ShellError::at(directory, error))?;
		let request = ShellRequest {
			key: slot.key(),
			..*self.request
		};
		let build = ShellBuild {
			current_key: &|_| self.is_current().then(|| slot.key().to_owned()),
			request: &request,
			..*self
		};
		let answer = if request.origin.is_command() {
			build.answer()
		} else {
			build.answer_with_profile()
		};
		remove_older_key(&request);
		slot.end();
		Ok(self.given(answer.map_err(|failure| failure.error)?))
	}

	fn captured(
		&self,
		work: &WorkFolder,
		handed: &BTreeMap<OsString, OsString>,
	) -> Result<Captured, ShellError> {
		let program = self
			.request
			.program
			.ok_or_else(|| ShellError::new("cannot tell where the program of check is"))?;
		let search_path = handed
			.get(OsStr::new(SEARCH_PATH))
			.map_or_default(OsString::as_os_str);
		let missing = missing_program(search_path).filter(|_| !self.request.origin.is_command());
		if let Some(name) = missing {
			return Err(ShellError::new(&format!("{name} not found")));
		}
		let shell_call = ShellCall {
			handed,
			program,
			request: self.request,
			work,
		};
		let run = |is_old_name| {
			self.capture
				.run_long(&shell_call.call(is_old_name))
				.map(|captured| work.captured(captured))
				.map_err(|error| ShellError::new(&format!("cannot start the shell: {error}")))
		};
		let first = run(false)?;
		if self.is_absent_in(&first, false) && self.request.origin.attribute().is_none() {
			run(true)
		} else {
			Ok(first)
		}
	}

	pub(crate) fn env(&self) -> Result<ShellEnv, ShellError> {
		let request = self.request;
		let is_flake = request.origin.is_flake();
		if is_flake && !request.root.join(FLAKE_FILE).exists() {
			return Err(ShellError::at(request.root, "no flake.nix here"));
		}
		fs::create_dir_all(request.directory)
			.map_err(|error| ShellError::at(request.directory, error))?;
		if is_flake {
			self.flake_env()
		} else if request.origin.is_command() {
			self.asked_env(COMMAND_SLOT)
		} else {
			self.asked_env(request.key)
		}
	}

	fn failed(&self, captured: &Captured) -> ShellError {
		let request = self.request;
		if let ShellOrigin::Command(word_list) = request.origin {
			return command_error(captured, word_list, request.root);
		}
		if self.is_absent_in(captured, true) || self.is_absent_in(captured, false) {
			return absent_shell_error(request.origin.attribute(), request.root);
		}
		let is_shell_started = KeyFile::of(request).has_profile();
		ShellError::failed(captured, is_shell_started, request.root)
	}

	fn flake_env(&self) -> Result<ShellEnv, ShellError> {
		let turn = self.turn()?;
		if let Some(env) = cached_env(self.request) {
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
		let kept = self.answer().and_then(|answer| self.kept(&answer.stored));
		file.remove_temporary();
		if kept.is_ok() {
			remove_older_key(self.request);
		} else {
			file.remove_unfinished();
		}
		kept
	}

	fn given(&self, answer: Answer) -> ShellEnv {
		ShellEnv {
			said: answer.said,
			tool_folder_list: answer.tool_folder_list,
			..answer.stored.env(self.request)
		}
	}

	fn is_absent_in(&self, captured: &Captured, is_old_name: bool) -> bool {
		self.request.origin.is_flake()
			&& !captured.passed()
			&& is_not_in_flake(
				&captured.error_text(),
				&flake_attribute(self.request.origin.attribute(), is_old_name),
			)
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
