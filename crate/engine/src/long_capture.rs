use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::sync::OnceLock;
use std::time::Duration;

use capture::{Call, Capture, Captured};
use clock::{Clock, SystemClock};
use proc::{
	Child, ChildEvent, Interrupt, InterruptStream, LocalFuture, ProcessSignal, Real, Runner as _,
	Signal, SignalSource as _, UninheritedEnv,
};
use tokio::runtime::Runtime;
use ui::{ChildExit, Stream};

use crate::call_program::call_program;

const GRACE: Duration = Duration::from_secs(2);

pub(crate) struct LongCapture {
	base: &'static dyn Capture,
	interrupt: OnceLock<Interrupt>,
	lowered_limit: Option<OsString>,
	runtime: fn() -> io::Result<Runtime>,
}

struct LongRun<'run> {
	captured: Captured,
	child: Box<dyn Child + 'run>,
	clock: &'run dyn Clock,
	interrupt: &'run OnceLock<Interrupt>,
	listener: Box<dyn InterruptStream + 'run>,
}

impl Capture for LongCapture {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		self.base.run(call)
	}

	fn run_long(&self, call: &Call) -> io::Result<Captured> {
		if self.interrupt.get().is_some() {
			return Err(interrupted());
		}
		let runtime = (self.runtime)()?;
		let _entered = runtime.enter();
		let clock = SystemClock::start();
		let word_list = self.lowered_limit.clone().into_iter().collect();
		let program = call_program(call).tell_launcher(word_list);
		let run = LongRun {
			captured: Captured::default(),
			listener: ProcessSignal.listen(&clock)?,
			child: Real::new(UninheritedEnv::NONE)
				.spawn(&program, None, &clock)
				.map_err(|error| error.source)?,
			clock: &clock,
			interrupt: &self.interrupt,
		};
		runtime.block_on(run.captured())
	}
}

impl LongCapture {
	pub(crate) const fn base(&self) -> &'static dyn Capture {
		self.base
	}

	pub(crate) fn interrupt(&self) -> Option<Interrupt> {
		self.interrupt.get().copied()
	}

	pub(crate) fn of_process(
		base: &'static dyn Capture,
		lowered_limit: Option<OsString>,
		runtime: fn() -> io::Result<Runtime>,
	) -> &'static Self {
		Box::leak(Box::new(Self {
			base,
			interrupt: OnceLock::new(),
			lowered_limit,
			runtime,
		}))
	}
}

impl<'run> LongRun<'run> {
	fn captured(mut self) -> LocalFuture<'run, io::Result<Captured>> {
		Box::pin(async move {
			loop {
				tokio::select! {
					biased;
					interrupt = self.listener.next() => {
						if let Some(known) = interrupt {
							let _: Option<()> = self.interrupt.set(known).ok();
						}
						self.stop().await;
						return Err(interrupted());
					}
					event = self.child.next() => match event {
						Some(ChildEvent::Exited(exit)) => {
							self.captured.code = exit_code(exit);
							return Ok(self.captured);
						}
						Some(told) => self.hear(told),
						None => return Ok(self.captured),
					},
				}
			}
		})
	}

	fn hear(&mut self, event: ChildEvent) {
		match event {
			ChildEvent::Bytes { byte_list, stream } => match stream {
				Stream::Stderr => self.captured.stderr.extend(byte_list),
				Stream::Stdout => self.captured.stdout.extend(byte_list),
			},
			ChildEvent::Chunk(_) | ChildEvent::Exited(_) | ChildEvent::Raw(_) => {}
			ChildEvent::ReadFailed {
				message,
				stream: _stream,
			} => self.captured.stderr.extend(message.into_bytes()),
		}
	}

	fn send(&mut self, signal: Signal) {
		self.child.note_session(signal);
		let _: Option<()> = self.child.signal(signal).ok();
	}

	fn stop(&mut self) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			self.send(Signal::Terminate);
			let mut patience = self.clock.sleep(GRACE);
			loop {
				tokio::select! {
					biased;
					event = self.child.next() => {
						if matches!(event, None | Some(ChildEvent::Exited(_))) {
							break;
						}
					}
					() = &mut patience => break,
				}
			}
			drop(patience);
			self.send(Signal::Kill);
			self.child.kill_session();
		})
	}
}

const fn exit_code(exit: Option<ChildExit>) -> Option<i32> {
	match exit {
		Some(ChildExit::Code(code)) => Some(code),
		Some(ChildExit::Signal(_)) | None => None,
	}
}

fn interrupted() -> io::Error {
	io::Error::from(ErrorKind::Interrupted)
}
