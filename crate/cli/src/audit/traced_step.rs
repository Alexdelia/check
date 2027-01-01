use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::thread::{Builder, scope};

use capture::{Call, Capture, Captured, LocalFuture, Step, StepEnd, StepRunner, on_thread};
use launcher::launcher_argument_list;
use rustix::event::{Timespec, poll};
use rustix::process::{Pid, Signal, kill_process};
use trace::{Access, Journal, Report, Supervised, Supervisor, Trace};
use tree::Tree;

use super::declared_input::StepRead;

const OWN_PROGRAM: &str = "/proc/self/exe";
const PAUSE: Timespec = Timespec {
	tv_nsec: 5_000_000,
	tv_sec: 0,
};

pub(crate) struct TracedStep<'run> {
	pub capture: &'static dyn Capture,
	pub error: RefCell<Option<io::Error>>,
	pub read_list: RefCell<Vec<StepRead>>,
	pub root: &'run Path,
	pub supervisor: &'run Supervisor,
	pub tree: &'run Tree,
}

impl Debug for TracedStep<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("TracedStep")
			.field("root", &self.root)
			.field("supervisor", &self.supervisor)
			.finish_non_exhaustive()
	}
}

impl StepRunner for TracedStep<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		Box::pin(async move {
			let journal = Journal::default();
			let supervised = self.supervisor.expect(&journal);
			let traced = traced(&step.call, supervised.word_list());
			let capture = self.capture;
			let ended = on_thread(move || watched(capture, &traced, supervised))
				.await
				.flatten();
			match ended {
				Ok((captured, report)) => {
					if let Err(reason) = report.trace {
						self.keep_error(io::Error::other(reason));
					}
					let read = self.read_by(&step.call, &journal.take_trace());
					self.read_list.borrow_mut().push(read);
					report.not_started.map_or(StepEnd::Ran(captured), |error| {
						StepEnd::NotStarted(error.to_string())
					})
				}
				Err(error) => StepEnd::NotStarted(error.to_string()),
			}
		})
	}
}

impl TracedStep<'_> {
	fn in_project(&self, path: &Path) -> Option<PathBuf> {
		let relative = path.strip_prefix(self.root).ok()?;
		self.tree.contains(relative).then(|| relative.to_path_buf())
	}

	fn keep_error(&self, error: io::Error) {
		let mut known = self.error.borrow_mut();
		if known.is_none() {
			*known = Some(error);
		}
	}

	fn named_set(&self, call: &Call) -> BTreeSet<PathBuf> {
		call.argv()
			.into_iter()
			.skip(1)
			.filter_map(|word| {
				self.in_project(&plain_path(&call.directory().join(word_path(word))))
			})
			.collect()
	}

	fn read_by(&self, call: &Call, trace: &Trace) -> StepRead {
		let read_set = trace
			.access_map
			.iter()
			.filter(|(_, access)| **access == Access::Read)
			.filter_map(|(path, _)| self.in_project(path))
			.collect();
		StepRead {
			named_set: self.named_set(call),
			read_set,
		}
	}
}

fn end(process_list: &[u32]) {
	for process in process_list {
		let known = i32::try_from(*process).ok().and_then(Pid::from_raw);
		if let Some(pid) = known {
			let _: Option<()> = kill_process(pid, Signal::KILL).ok();
		}
	}
}

fn plain_path(path: &Path) -> PathBuf {
	path.components()
		.filter(|component| *component != Component::CurDir)
		.collect()
}

fn traced(call: &Call, word_list: &[OsString]) -> Call {
	let base = Call::new(OWN_PROGRAM, call.directory())
		.argument_list(launcher_argument_list(word_list))
		.argument_list(call.argv())
		.with_stdin(call.stdin());
	let scoped = if call.inherits_env() {
		base
	} else {
		base.env_clear()
	};
	call.env_list()
		.iter()
		.fold(scoped, |known, entry| match &entry.value {
			Some(value) => known.env(&entry.name, value),
			None => known.env_remove(&entry.name),
		})
}

fn watched(
	capture: &dyn Capture,
	traced: &Call,
	mut supervised: Supervised,
) -> io::Result<(Captured, Report)> {
	scope(|scope| {
		let running = Builder::new().spawn_scoped(scope, || capture.run(traced))?;
		while !running.is_finished() && !supervised.has_arrived() {
			let _: Option<usize> = poll(&mut [], Some(&PAUSE)).ok();
		}
		if supervised.has_arrived() {
			end(&supervised.left_after_the_command());
		}
		let captured = running
			.join()
			.map_err(|_panic| io::Error::other("the thread that reads its output was lost"))??;
		Ok((captured, supervised.report()))
	})
}

fn word_path(word: &OsStr) -> &Path {
	let text = word.to_str().unwrap_or_default();
	text.strip_prefix('-')
		.and_then(|flag| flag.split_once('='))
		.map_or_else(|| Path::new(word), |(_, value)| Path::new(value))
}
