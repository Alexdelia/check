use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use capture::{Call, LocalFuture, Step, StepEnd, StepRunner};
use pipeline::StopSignal;
use proc::{BoundedRun, Leftover, RunStop};
use rust::BuiltUnitSet;
use trace::{Cut, PartStep, PartedEnd, Supervised, TracedStep};
use ui::Label;

use crate::check_job::JOB_VARIABLE;
use crate::check_run::CheckRun;
use crate::interpreter::LostInterpreter;
use crate::lane_run::LaneRun;
use crate::part_end::part_list_after;
use crate::program_path::{ProgramFound, ProgramSearch};
use crate::slot_holding::SlotHolding;
use crate::step_end::end_text;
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
	pub(crate) fn is_stopped(&self) -> bool {
		self.stop.is_stopped()
			|| self.run.is_failed_fast.get()
			|| self.run.session.proceed().is_err()
	}

	pub(crate) fn keep_unit_set(&self, run: &BoundedRun) {
		let Some(found) = BuiltUnitSet::of(&run.finished.stdout) else {
			return;
		};
		self.unit_set
			.borrow_mut()
			.get_or_insert_default()
			.add(found);
	}

	pub(crate) fn label(&self, label: &str) -> Label {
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

	pub(crate) fn record(&self, call: &Call, duration: Duration, run: &BoundedRun) {
		self.record_list.borrow_mut().push(StepRecord {
			argv: text_of(&call.argv()),
			duration,
			end: end_text(run),
			folder: call.directory().to_path_buf(),
			is_over_limit: run.stop == Some(RunStop::OutputLimit),
		});
	}

	pub(crate) fn refusal(&self, call: &Call) -> Option<String> {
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

	pub(crate) fn widened(&self, call: Call) -> Call {
		match self.slot {
			Some(holding) => call.env(JOB_VARIABLE, self.run.slot.widened(holding).to_string()),
			None => call,
		}
	}

	pub(crate) fn word_list(&self, supervised: Option<&Supervised>) -> Vec<OsString> {
		self.run
			.host
			.lowered_limit()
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
		Box::pin(async { LaneRun::new(self, None).ended(step).await })
	}
}

impl TracedStep for StepLane<'_> {
	fn run_in_parts<'run>(&'run self, step: PartStep<'run>) -> LocalFuture<'run, PartedEnd> {
		Box::pin(async move {
			let cut = Cut {
				document_folder: step.document_folder.map(Path::to_path_buf),
				start_rule: step.start_rule,
			};
			if self.is_stopped() {
				return PartedEnd {
					changed_list: Vec::new(),
					end: StepEnd::Stopped,
					part_list: Vec::new(),
				};
			}
			let run = LaneRun::new(self, Some(cut));
			let end = run.ended(step.step).await;
			let part_list = part_list_after(run.part_list.into_inner(), &end);
			PartedEnd {
				changed_list: run.changed_list.into_inner(),
				end,
				part_list,
			}
		})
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
