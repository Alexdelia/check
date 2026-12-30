use app::{Context, Exit};
use capture::Call;
use hook::HookDirectory;
use workspace::repository_error;

use crate::forwarded::forwarded;
use crate::pinned::PINNED_VARIABLE;
use crate::run_error::RunError;
use crate::{EngineHost, HookRequest};

pub(crate) struct KeptHook<'run> {
	pub host: &'run EngineHost<'run>,
	pub request: &'run HookRequest,
}

impl KeptHook<'_> {
	pub(crate) fn ended(&self, context: &mut Context<'_>) -> Result<Exit, RunError> {
		let pinned = self.host.caller.variable(PINNED_VARIABLE);
		if pinned.is_some_and(|value| !value.is_empty()) {
			return Ok(Exit::Ok);
		}
		let directory = &self.host.caller.directory;
		let found = HookDirectory::find_running(self.host.capture, directory).map_err(|error| {
			repository_error(self.host.capture, directory).map_or_else(
				|| RunError {
					help: error.help.clone(),
					..unavailable(error.message.clone())
				},
				RunError::from,
			)
		})?;
		let Some(program) = found.legacy(self.request.event) else {
			return Ok(Exit::Ok);
		};
		let call = Call::new(&program, directory)
			.argument_list(&self.request.argument_list)
			.with_stdin(self.request.stdin.as_slice());
		let captured = self.host.capture.run(&call).map_err(|error| {
			unavailable(format!(
				"cannot run {program}: {error}",
				program = program.display()
			))
		})?;
		let exit = forwarded(context.stdio, &captured);
		if exit != Exit::Ok {
			let text = format!(
				"check: stopped by {name}, {ending}\n",
				ending = captured.code.map_or_else(
					|| "ended by a signal".to_owned(),
					|code| format!("exit code {code}")
				),
				name = program.file_name().unwrap_or_default().to_string_lossy()
			);
			let _: Option<()> = context.stdio.machine().err(&text).ok();
		}
		Ok(exit)
	}
}

const fn unavailable(message: String) -> RunError {
	RunError::new(Exit::Unavailable, message)
}
