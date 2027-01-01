use std::fs::File;
use std::io::{self, ErrorKind, Write as _};
use std::os::unix::process::CommandExt as _;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread::{self, Builder};

use crate::{Call, CallEnv, Capture, Captured};

#[derive(Clone, Copy, Debug, Default)]
pub struct System;

impl Capture for System {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		if call.stdin().is_empty() {
			return command(call).spawn().and_then(captured);
		}
		let (sender, receiver) = mpsc::channel::<ChildStdin>();
		thread::scope(move |scope| {
			let _writer = Builder::new().spawn_scoped(scope, move || {
				receiver.recv().map_or(Ok(()), |mut pipe| {
					ignore_closed(pipe.write_all(call.stdin()))
				})
			})?;
			let mut child = command(call).spawn()?;
			let _: Option<()> = child.stdin.take().and_then(|input| sender.send(input).ok());
			captured(child)
		})
	}
}

#[must_use]
pub fn replaced_by(call: &Call) -> io::Error {
	replaced(call, Stdio::inherit(), Stdio::inherit())
}

#[must_use]
pub fn replaced_into(call: &Call, stdout: File, stderr: File) -> io::Error {
	replaced(call, Stdio::from(stdout), Stdio::from(stderr))
}

fn captured(child: Child) -> io::Result<Captured> {
	child.wait_with_output().map(|output| Captured {
		code: output.status.code(),
		stderr: output.stderr,
		stdout: output.stdout,
	})
}

fn command(call: &Call) -> Command {
	let argv = call.argv();
	let mut command = Command::new(argv.first().copied().unwrap_or_default());
	let wired = command
		.args(argv.iter().skip(1))
		.current_dir(call.directory())
		.stdin(if call.stdin().is_empty() {
			Stdio::null()
		} else {
			Stdio::piped()
		})
		.stdout(Stdio::piped())
		.stderr(Stdio::piped());
	let scoped = if call.inherits_env() {
		wired
	} else {
		wired.env_clear()
	};
	let _: &mut Command = call.env_list().iter().fold(scoped, with_env);
	command
}

fn ignore_closed(written: io::Result<()>) -> io::Result<()> {
	match written {
		Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
		other => other,
	}
}

fn replaced(call: &Call, stdout: Stdio, stderr: Stdio) -> io::Error {
	command(call)
		.stdin(Stdio::inherit())
		.stdout(stdout)
		.stderr(stderr)
		.exec()
}

fn with_env<'command>(command: &'command mut Command, setting: &CallEnv) -> &'command mut Command {
	match setting.value.as_ref() {
		Some(value) => command.env(&setting.name, value),
		None => command.env_remove(&setting.name),
	}
}
