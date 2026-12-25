use std::ffi::OsString;
use std::path::Path;

use app::Exit;
use capture::{Call, replaced_by};
use ui::Stdio;

use crate::EngineHost;
use crate::forwarded::forwarded;
use crate::run_error::RunError;

pub(crate) const PINNED_VARIABLE: &str = "CHECK_PINNED";

#[derive(Clone, Copy, Debug)]
pub(crate) struct PinnedRun<'run> {
	pub argument_list: &'run [OsString],
	pub host: &'run EngineHost<'run>,
	pub program: &'run Path,
	pub stdin: &'run [u8],
}

impl PinnedRun<'_> {
	fn call(&self) -> Call {
		Call::new(self.program, &self.host.caller.directory)
			.argument_list(self.argument_list.iter().skip(1))
			.env(PINNED_VARIABLE, "1")
	}

	pub(crate) fn run(&self, stdio: &mut Stdio) -> Result<Exit, RunError> {
		let call = self.call();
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
				program = self.program.display()
			),
		)
	}
}
