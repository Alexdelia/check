use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::mem;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::time::Duration;

use capture::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner};
use pipeline::StopSignal;
use proc::{BoundedRun, End, Leftover, RunBound, RunHook, RunStop, SpawnErrorKind};
use rust::BuiltUnitSet;
use trace::Supervised;
use ui::{ChildLine, Label};

use crate::brief_helper::BriefHelper;
use crate::call_program::call_program;
use crate::check_job::JOB_VARIABLE;
use crate::check_run::CheckRun;
use crate::interpreter::LostInterpreter;
use crate::program_path::{ProgramFound, ProgramSearch};
use crate::report_wait::ReportWait;
use crate::slot_holding::SlotHolding;
use crate::step_end::{end_text, step_end};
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
			let word_list = self.word_list(supervised.as_ref());
			let brief_helper = BriefHelper::default();
			let spawned = |leader| brief_helper.follow(leader);
			let session_list = || {
				brief_helper.look();
				supervised.as_ref().map_or_default(Supervised::session_list)
			};
			let line = |line: &ChildLine| {
				if let Some(told) = step.line {
					told(&String::from_utf8_lossy(line.as_bytes()));
				}
			};
			let bound = RunBound {
				ends_leftover: true,
				hook: RunHook {
					line: &line,
					spawned: &spawned,
					..RunHook::default()
				},
				limit: Some(limit),
				session_list: Some(&session_list),
				stopped: Some(Box::pin(self.stop.stopped())),
				..RunBound::default()
			};
			let program = call_program(&call).tell_launcher(word_list);
			let running = self.stopwatch.running();
			let ended = self
				.run
				.session
				.run_bounded(self.label(step.label), None, program, bound)
				.await;
			drop(running);
			let was_cut = ended.as_ref().map_or(true, |run| run.stop.is_some());
			if let Some(known) = supervised {
				self.keep_report(known, was_cut).await;
			}
			let mut run = ended.ok()?;
			let left_list = brief_helper.without(mem::take(&mut run.leftover_list));
			self.leftover_list.borrow_mut().extend(left_list);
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
			let wait = ReportWait {
				clock: self.run.session.clock(),
				stop: self.stop,
				was_cut,
			};
			let Ok(mut report) = wait.report(supervised).await else {
				return self.trace_report.borrow_mut().lose();
			};
			let ended_list = report.ended_list.drain(..).map(|ended| Leftover {
				name: ended.name,
				pid: ended.process,
			});
			self.leftover_list.borrow_mut().extend(ended_list);
			self.trace_report.borrow_mut().add(report, was_cut);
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

	fn word_list(&self, supervised: Option<&Supervised>) -> Vec<OsString> {
		let limit = self
			.run
			.host
			.file_limit
			.filter(|limit| limit.command < limit.own);
		limit
			.map(|known| known.word())
			.into_iter()
			.chain(supervised.map_or_default(|known| known.word_list().to_vec()))
			.collect()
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

fn search_path(call: &Call) -> Option<OsString> {
	call.env_list()
		.iter()
		.rev()
		.find(|entry| entry.name.as_bytes() == b"PATH")
		.and_then(|entry| entry.value.clone())
}

fn text_of(argv: &[&OsStr]) -> String {
	argv.iter()
		.map(|word| word.to_string_lossy())
		.collect::<Vec<_>>()
		.join(" ")
}
