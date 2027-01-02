use std::cell::RefCell;
use std::mem;
use std::time::Duration;

use capture::{Captured, LocalFuture, Step, StepEnd};
use proc::{BoundedRun, End, Leftover, RunBound, RunHook, SpawnErrorKind};
use trace::{Changed, Cut, Part, Supervised};
use ui::ChildLine;

use crate::brief_helper::BriefHelper;
use crate::call_program::call_program;
use crate::report_wait::ReportWait;
use crate::step_end::step_end;
use crate::step_lane::{Refused, StepLane};

pub(crate) struct LaneRun<'lane, 'run> {
	pub changed_list: RefCell<Vec<Changed>>,
	pub cut: Option<Cut>,
	pub lane: &'lane StepLane<'run>,
	pub part_list: RefCell<Vec<Part>>,
}

impl<'lane, 'run> LaneRun<'lane, 'run> {
	fn bounded<'step>(
		&'step self,
		step: &'step Step<'step>,
		limit: Duration,
	) -> LocalFuture<'step, Option<BoundedRun>> {
		Box::pin(async move {
			let call = self.lane.widened(step.call.clone());
			let supervised = self
				.lane
				.tracer
				.map(|tracer| tracer.expect(self.cut.clone()));
			let word_list = self.lane.word_list(supervised.as_ref());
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
				stopped: Some(Box::pin(self.lane.stop.stopped())),
				..RunBound::default()
			};
			let program = call_program(&call).tell_launcher(word_list);
			let running = self.lane.stopwatch.running();
			let ended = self
				.lane
				.run
				.session
				.run_bounded(self.lane.label(step.label), None, program, bound)
				.await;
			drop(running);
			let was_cut = ended.as_ref().map_or(true, |run| run.stop.is_some());
			if let Some(known) = supervised {
				self.keep_report(known, was_cut).await;
			}
			let mut run = ended.ok()?;
			let left_list = brief_helper.without(mem::take(&mut run.leftover_list));
			self.lane.leftover_list.borrow_mut().extend(left_list);
			Some(run)
		})
	}

	pub(crate) fn ended<'step>(&'step self, step: Step<'step>) -> LocalFuture<'step, StepEnd> {
		Box::pin(async move {
			if let Some(cause) = self.lane.refusal(&step.call) {
				return StepEnd::NotStarted(cause);
			}
			let limit = self.lane.stopwatch.remaining();
			if limit.is_zero() {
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
			if self.lane.is_stopped() {
				return StepEnd::Stopped;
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
				stop: self.lane.stop,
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
			self.changed_list
				.borrow_mut()
				.extend_from_slice(&report.changed_list);
			self.part_list.borrow_mut().append(&mut report.part_list);
			self.lane.trace_report.borrow_mut().add(report, was_cut);
		})
	}

	pub(crate) const fn new(lane: &'lane StepLane<'run>, cut: Option<Cut>) -> Self {
		Self {
			changed_list: RefCell::new(Vec::new()),
			cut,
			lane,
			part_list: RefCell::new(Vec::new()),
		}
	}
}
