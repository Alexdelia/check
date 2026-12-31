use std::cell::{Cell, RefCell};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::time::Duration;

use capture::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner};
use pipeline::StopSignal;
use proc::{BoundedRun, End, RunBound, RunHook, RunStop, SpawnErrorKind};
use rust::BuiltUnitSet;
use trace::tracer_argument_list;
use ui::{ChildExit, ChildLine, Label};

use crate::call_program::call_program;
use crate::check_job::JOB_VARIABLE;
use crate::check_run::CheckRun;
use crate::interpreter::LostInterpreter;
use crate::program_path::{ProgramFound, ProgramSearch};
use crate::slot_holding::SlotHolding;
use crate::step_record::StepRecord;
use crate::stopwatch::Stopwatch;

#[derive(Clone, Debug)]
pub(crate) struct Tracer {
	pub folder: PathBuf,
	pub program: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Refused {
	BySystem,
	NotExecutable(PathBuf),
	WithoutInterpreter(LostInterpreter),
}

pub(crate) struct StepLane<'run> {
	pub name: &'run str,
	pub record_list: RefCell<Vec<StepRecord>>,
	pub refused: RefCell<Option<Refused>>,
	pub run: &'run CheckRun<'run>,
	pub slot: Option<&'run SlotHolding>,
	pub started: Cell<usize>,
	pub stop: &'run StopSignal,
	pub stopwatch: &'run Stopwatch<'run>,
	pub tracer: Option<Tracer>,
	pub unit_set: RefCell<Option<BuiltUnitSet>>,
}

impl<'run> StepLane<'run> {
	fn call_of(&self, call: Call) -> Call {
		let Some(tracer) = &self.tracer else {
			return call;
		};
		let number = self.started.get();
		let output = tracer.folder.join(number.to_string());
		let base = Call::new(tracer.program.clone(), call.directory())
			.argument_list(tracer_argument_list(&output))
			.argument_list(call.argv())
			.with_stdin(call.stdin())
			.env_clear();
		call.env_list()
			.iter()
			.fold(base, |known, entry| match &entry.value {
				Some(value) => known.env(&entry.name, value),
				None => known,
			})
	}

	pub(crate) fn is_stopped(&self) -> bool {
		self.stop.is_stopped()
			|| self.run.is_failed_fast.get()
			|| self.run.session.proceed().is_err()
	}

	fn keep_unit_set(&self, run: &BoundedRun) {
		let Some(found) = BuiltUnitSet::of(&run.finished.stdout) else {
			return;
		};
		self.unit_set
			.borrow_mut()
			.get_or_insert_default()
			.add(found);
	}

	fn label(&self, label: &str) -> Label {
		let is_own = label
			.strip_prefix(self.name)
			.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
		let text = if label == self.name {
			format!("{label}.1")
		} else if is_own {
			label.to_owned()
		} else {
			format!("{name}.{label}", name = self.name)
		};
		Label::parse(&text).unwrap_or(ui::label!("check"))
	}

	pub(crate) fn new(
		name: &'run str,
		run: &'run CheckRun<'run>,
		stop: &'run StopSignal,
		stopwatch: &'run Stopwatch<'run>,
	) -> Self {
		Self {
			name,
			record_list: RefCell::default(),
			refused: RefCell::default(),
			run,
			slot: None,
			started: Cell::new(0),
			stop,
			stopwatch,
			tracer: None,
			unit_set: RefCell::default(),
		}
	}

	pub(crate) fn output_limit_reached(&self) -> bool {
		self.record_list
			.borrow()
			.iter()
			.any(|record| record.is_over_limit)
	}

	fn record(&self, call: &Call, duration: Duration, run: &BoundedRun) {
		self.record_list.borrow_mut().push(StepRecord {
			argv: text_of(&call.argv()),
			duration,
			end: end_text(run),
			folder: call.directory().to_path_buf(),
			is_over_limit: run.stop == Some(RunStop::OutputLimit),
		});
	}

	fn refusal(&self, call: &Call) -> Option<String> {
		let search_path = search_path(call);
		let argv = call.argv();
		let program = ProgramSearch {
			directory: call.directory(),
			name: argv.first().copied().unwrap_or_default(),
			search_path: search_path.as_deref(),
		};
		match program.found() {
			ProgramFound::Absent => Some("not found on the PATH of the check".to_owned()),
			ProgramFound::NotExecutable(path) => {
				drop(self.refused.replace(Some(Refused::NotExecutable(path))));
				Some("it is not executable".to_owned())
			}
			ProgramFound::Ready => None,
			ProgramFound::WithoutInterpreter(interpreter) => {
				let cause = interpreter.cause();
				drop(
					self.refused
						.replace(Some(Refused::WithoutInterpreter(interpreter))),
				);
				Some(cause)
			}
		}
	}

	fn started<'step>(&'step self, step: Step<'step>) -> LocalFuture<'step, StepEnd> {
		Box::pin(async move {
			if let Some(cause) = self.refusal(&step.call) {
				return StepEnd::NotStarted(cause);
			}
			let limit = self.stopwatch.remaining();
			if limit.is_zero() {
				return StepEnd::TimedOut(Captured::default());
			}
			let running = self.stopwatch.running();
			self.started.set(self.started.get().saturating_add(1));
			let call = self.call_of(self.widened(step.call.clone()));
			let clock = self.run.session.clock();
			let begun = clock.elapsed();
			let line = |line: &ChildLine| {
				if let Some(told) = step.line {
					told(&String::from_utf8_lossy(line.as_bytes()));
				}
			};
			let bound = RunBound {
				hook: RunHook {
					line: &line,
					..RunHook::default()
				},
				limit: Some(limit),
				stopped: Some(Box::pin(self.stop.stopped())),
				..RunBound::default()
			};
			let ended = self
				.run
				.session
				.run_bounded(self.label(step.label), None, call_program(&call), bound)
				.await;
			drop(running);
			let Ok(run) = ended else {
				return StepEnd::Stopped;
			};
			self.record(&step.call, clock.elapsed().saturating_sub(begun), &run);
			self.keep_unit_set(&run);
			if self.is_stopped() {
				return StepEnd::Stopped;
			}
			if run.finished.end == End::SpawnFailed(SpawnErrorKind::Other) {
				drop(self.refused.replace(Some(Refused::BySystem)));
			}
			step_end(&run)
		})
	}

	fn widened(&self, call: Call) -> Call {
		match self.slot {
			Some(holding) => call.env(JOB_VARIABLE, self.run.slot.widened(holding).to_string()),
			None => call,
		}
	}
}

impl StepRunner for StepLane<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		if self.is_stopped() {
			return Box::pin(async { StepEnd::Stopped });
		}
		self.started(step)
	}
}

fn end_text(run: &BoundedRun) -> String {
	match (run.stop, run.finished.end) {
		(Some(RunStop::OutputLimit), _) => "stopped, more than 64 MiB of output".to_owned(),
		(Some(RunStop::Stopped), _) => "stopped".to_owned(),
		(Some(RunStop::TimedOut), _) => "timed out".to_owned(),
		(None, End::Exited(Some(ChildExit::Code(code)))) => format!("exit code {code}"),
		(None, End::Exited(Some(ChildExit::Signal(signal)))) => format!("signal {signal}"),
		(None, End::Exited(None)) => "unknown end".to_owned(),
		(None, End::SpawnFailed(kind)) => format!("not started, {kind:?}"),
	}
}

fn search_path(call: &Call) -> Option<OsString> {
	call.env_list()
		.iter()
		.rev()
		.find(|entry| entry.name.as_bytes() == b"PATH")
		.and_then(|entry| entry.value.clone())
}

fn step_end(run: &BoundedRun) -> StepEnd {
	let captured = |code| Captured {
		code,
		stderr: run.finished.stderr.clone(),
		stdout: run.finished.stdout.clone(),
	};
	match (run.stop, run.finished.end) {
		(Some(RunStop::Stopped), _) => StepEnd::Stopped,
		(Some(RunStop::TimedOut), _) => StepEnd::TimedOut(captured(None)),
		(None, End::Exited(Some(ChildExit::Code(code)))) => StepEnd::Ran(captured(Some(code))),
		(Some(RunStop::OutputLimit), _) | (None, End::Exited(_)) => StepEnd::Ran(captured(None)),
		(None, End::SpawnFailed(kind)) => StepEnd::NotStarted(refusal_text(kind).to_owned()),
	}
}

const fn refusal_text(kind: SpawnErrorKind) -> &'static str {
	match kind {
		SpawnErrorKind::LauncherMissing | SpawnErrorKind::NotFound => {
			"the program of its first line is not found"
		}
		SpawnErrorKind::NotExecutable => "the system does not let it run",
		SpawnErrorKind::Other | SpawnErrorKind::Unrecorded => {
			"the system refused, the run log has its words"
		}
	}
}

fn text_of(argv: &[&OsStr]) -> String {
	argv.iter()
		.map(|word| word.to_string_lossy())
		.collect::<Vec<_>>()
		.join(" ")
}
