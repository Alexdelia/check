use std::ffi::OsString;

use app::Exit;
use capture::{Call, replaced_by};
use ui::Stdio;
use workspace::PinnedOpening;

use crate::EngineHost;
use crate::forwarded::forwarded;
use crate::run_error::RunError;
use crate::run_hint::CONFIG_OPTION;

pub(crate) const PINNED_VARIABLE: &str = "CHECK_PINNED";

const OPTION_END: &str = "--";

#[derive(Clone, Copy, Debug)]
pub(crate) struct PinnedRun<'run> {
	pub argument_list: &'run [OsString],
	pub host: &'run EngineHost<'run>,
	pub opening: &'run PinnedOpening,
	pub stdin: &'run [u8],
}

impl PinnedRun<'_> {
	fn argument_list(&self) -> Vec<OsString> {
		let mut argument_list: Vec<OsString> = self.argument_list.iter().skip(1).cloned().collect();
		if let Some(path) = &self.opening.named_by_variable {
			let end = argument_list
				.iter()
				.position(|word| word == OPTION_END)
				.unwrap_or(argument_list.len());
			drop(argument_list.splice(end..end, [CONFIG_OPTION.into(), path.into()]));
		}
		argument_list
	}

	fn call(&self) -> Call {
		Call::new(&self.opening.program, &self.host.caller.directory)
			.argument_list(self.argument_list())
			.env(PINNED_VARIABLE, "1")
	}

	pub(crate) fn run(&self, stdio: &mut Stdio) -> Result<Exit, RunError> {
		let call = self.call();
		if let Some(limit) = self.host.file_limit {
			limit.give_back();
		}
		if self.stdin.is_empty() {
			return Err(self.unavailable(&replaced_by(&call).to_string()));
		}
		let captured = self
			.host
			.capture
			.run(&call.with_stdin(self.stdin))
			.map_err(|error| self.unavailable(&error.to_string()))?;
		Ok(forwarded(stdio, &captured))
	}

	fn unavailable(&self, cause: &str) -> RunError {
		RunError::new(
			Exit::Unavailable,
			format!(
				"cannot run the check of the dev shell, {program}: {cause}",
				program = self.opening.program.display()
			),
		)
	}
}
