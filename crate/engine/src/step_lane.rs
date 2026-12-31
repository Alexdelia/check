use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::time::Duration;

use capture::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner, on_thread};
use pipeline::StopSignal;
use proc::{BoundedRun, End, Leftover, RunBound, RunHook, RunStop, SpawnErrorKind};
use rust::BuiltUnitSet;
use trace::Supervised;
use ui::{ChildExit, ChildLine, Label};

use crate::call_program::call_program;
use crate::check_job::JOB_VARIABLE;
use crate::check_run::CheckRun;
use crate::interpreter::LostInterpreter;
use crate::program_path::{ProgramFound, ProgramSearch};
use crate::slot_holding::SlotHolding;
use crate::step_record::StepRecord;
use crate::stopwatch::Stopwatch;
use crate::trace_report::TraceReport;
use crate::tracing::Tracer;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Refused {
	BySystem,
	NotExecutable(PathBuf),
	WithoutInterpreter(LostInterpreter),
}

pub(crate) struct StepLane<'run> {
	pub leftover_list: RefCell<Vec<Leftover>>,
	pub name: &'run str,
	pub record_list: RefCell<Vec<StepRecord>>,
	pub refused: RefCell<Option<Refused>>,
	pub run: &'run CheckRun<'run>,
	pub slot: Option<&'run SlotHolding>,
	pub stop: &'run StopSignal,
	pub stopwatch: &'run Stopwatch<'run>,
	pub trace_report: RefCell<TraceReport>,
	pub tracer: Option<&'run Tracer>,
	pub unit_set: RefCell<Option<BuiltUnitSet>>,
}

impl<'run> StepLane<'run> {
	fn bounded<'step>(
		&'step self,
		step: &'step Step<'step>,
		limit: Duration,
	) -> LocalFuture<'step, Option<BoundedRun>> {
		Box::pin(async move {
			let call = self.widened(step.call.clone());
			let supervised = self.tracer.map(Tracer::expect);
			let word_list = supervised
				.as_ref()
				.map_or_default(|known| known.word_list().to_vec());
			let session_list = || supervised.as_ref().map_or_default(Supervised::session_list);
			let line = |line: &ChildLine| {
				if let Some(told) = step.line {
					told(&String::from_utf8_lossy(line.as_bytes()));
				}
			};
			let bound = RunBound {
				ends_leftover: true,
				hook: RunHook {
					line: &line,
					..RunHook::default()
				},
				limit: Some(limit),
				session_list: Some(&session_list),
				stopped: Some(Box::pin(self.stop.stopped())),
				..RunBound::default()
			};
			let program = call_program(&call).tell_launcher(word_list);
			let running = self.stopwatch.running();
			let mut run = self
				.run
				.session
				.run_bounded(self.label(step.label), None, program, bound)
				.await
				.ok()?;
			drop(running);
			self.leftover_list
				.borrow_mut()
				.append(&mut run.leftover_list);
			if let Some(known) = supervised {
				self.keep_report(known, run.stop.is_some()).await;
			}
			Some(run)
		})
	}

	pub(crate) fn is_stopped(&self) -> bool {
		self.stop.is_stopped()
			|| self.run.is_failed_fast.get()
			|| self.run.session.proceed().is_err()
	}

	fn keep_report(&self, supervised: Supervised, was_cut: bool) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			if let Ok(report) = on_thread(move || supervised.report()).await {
				self.trace_report.borrow_mut().add(report, was_cut);
			}
		})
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
			leftover_list: RefCell::default(),
			name,
			record_list: RefCell::default(),
			refused: RefCell::default(),
			run,
			slot: None,
			stop,
			stopwatch,
			trace_report: RefCell::default(),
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
			let clock = self.run.session.clock();
			let begun = clock.elapsed();
			let Some(run) = self.bounded(&step, limit).await else {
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
