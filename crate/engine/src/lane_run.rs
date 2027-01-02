use std::cell::{Cell, RefCell};
use std::mem;
use std::time::Duration;

use capture::{Captured, LocalFuture, Step, StepEnd};
use proc::{BoundedRun, End, Leftover, RunBound, RunHook, RunStop, SpawnErrorKind};
use trace::{Cut, Part, Supervised};
use ui::ChildLine;

use crate::brief_helper::BriefHelper;
use crate::call_program::call_program;
use crate::idle_limit::WorkOfProcesses;
use crate::report_wait::ReportWait;
use crate::session_work::{is_silent_builder, session_work};
use crate::step_end::step_end;
use crate::step_lane::{Refused, StepLane};

const GRACE: Duration = Duration::from_secs(1);

pub(crate) struct LaneRun<'lane, 'run> {
	pub cut: Option<Cut>,
	pub lane: &'lane StepLane<'run>,
	pub part_list: RefCell<Vec<Part>>,
}

impl<'lane, 'run> LaneRun<'lane, 'run> {
	fn bounded<'step>(
		&'step self,
		step: &'step Step<'step>,
		limit: Option<Duration>,
	) -> LocalFuture<'step, Option<BoundedRun>> {
		Box::pin(async move {
			let call = self.lane.widened(step.call.clone());
			let tracer = self.lane.tracer;
			let supervised = tracer.map(|known| known.expect(self.cut.clone()));
			let brief_helper = BriefHelper::default();
			let leader_of = Cell::new(None);
			let spawned = |leader| {
				leader_of.set(Some(leader));
				brief_helper.follow(leader);
			};
			let work = || leader_of.get().map_or(Duration::ZERO, session_work);
			let is_builder = is_silent_builder(step.label, &call);
			let session_list = || {
				brief_helper.look();
				supervised.as_ref().map_or_default(Supervised::session_list)
			};
			let line = |line: &ChildLine| {
				if is_builder {
					self.lane.stopwatch.sign();
				}
				if let Some(told) = step.line {
					told(&String::from_utf8_lossy(line.as_bytes()));
				}
			};
			let bound = RunBound {
				ends_leftover: true,
				grace: Some(GRACE),
				hook: RunHook {
					line: &line,
					spawned: &spawned,
					..RunHook::default()
				},
				limit,
				session_list: Some(&session_list),
				stopped: Some(self.stopped(is_builder, &work)),
			};
			let program =
				call_program(&call).tell_launcher(self.lane.word_list(supervised.as_ref()));
			let running = self.lane.stopwatch.running();
			let ended = self
				.lane
				.run
				.session
				.run_bounded(self.lane.label(step.label), None, program, bound)
				.await;
			drop(running);
			self.without_leftover(ended.ok(), supervised, &brief_helper)
				.await
		})
	}

	pub(crate) fn ended<'step>(&'step self, step: Step<'step>) -> LocalFuture<'step, StepEnd> {
		Box::pin(async move {
			if let Some(cause) = self.lane.refusal(&step.call) {
				return StepEnd::NotStarted(cause);
			}
			let limit = self.lane.stopwatch.remaining();
			if limit.is_some_and(|left| left.is_zero()) {
				return StepEnd::TimedOut(Captured::default());
			}
			let clock = self.lane.run.session.clock();
			let begun = clock.elapsed();
			let Some(run) = self.bounded(&step, limit).await else {
				return StepEnd::Stopped;
			};
			self.lane
				.record(&step.call, clock.elapsed().saturating_sub(begun), &run);
			self.lane.keep_unit_set(&run);
			if self.lane.run.cut.is_interrupted() {
				return StepEnd::Stopped;
			}
			if run.stop == Some(RunStop::Stopped) && !self.lane.is_stopped() {
				return StepEnd::TimedOut(Captured {
					code: None,
					stderr: run.finished.stderr,
					stdout: run.finished.stdout,
				});
			}
			if run.finished.end == End::SpawnFailed(SpawnErrorKind::Other) {
				drop(self.lane.refused.replace(Some(Refused::BySystem)));
			}
			step_end(&run)
		})
	}

	fn keep_report(&self, supervised: Supervised, was_cut: bool) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			let wait = ReportWait {
				clock: self.lane.run.session.clock(),
				cut: self.lane.run.cut,
				was_cut,
			};
			let Ok(mut report) = wait.report(supervised).await else {
				return self.lane.trace_report.borrow_mut().lose();
			};
			let ended_list = report.ended_list.drain(..).map(|ended| Leftover {
				name: ended.name,
				pid: ended.process,
			});
			self.lane.leftover_list.borrow_mut().extend(ended_list);
			self.part_list.borrow_mut().append(&mut report.part_list);
			self.lane.trace_report.borrow_mut().add(report, was_cut);
		})
	}

	pub(crate) const fn new(lane: &'lane StepLane<'run>, cut: Option<Cut>) -> Self {
		Self {
			cut,
			lane,
			part_list: RefCell::new(Vec::new()),
		}
	}

	fn stopped<'call>(
		&'call self,
		is_builder: bool,
		work: &'call WorkOfProcesses<'call>,
	) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			tokio::select! {
				biased;
				() = self.lane.run.cut.due() => {}
				() = self.lane.stopwatch.silent_too_long(is_builder.then_some(work)) => {}
			}
		})
	}

	fn without_leftover<'call>(
		&'call self,
		ended: Option<BoundedRun>,
		supervised: Option<Supervised>,
		brief_helper: &'call BriefHelper,
	) -> LocalFuture<'call, Option<BoundedRun>> {
		Box::pin(async move {
			let was_cut = ended.as_ref().is_none_or(|run| run.stop.is_some());
			if let Some(known) = supervised {
				self.keep_report(known, was_cut).await;
			}
			let mut run = ended?;
			let left_list = brief_helper.without(mem::take(&mut run.leftover_list));
			self.lane.leftover_list.borrow_mut().extend(left_list);
			Some(run)
		})
	}
}
