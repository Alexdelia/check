use std::cell::RefCell;
use std::mem;
use std::time::Duration;

use capture::{Captured, LocalFuture, Step, StepEnd};
use proc::{BoundedRun, End, Leftover, RunBound, RunHook, SpawnErrorKind};
use trace::{Changed, Cut, Part, Supervised};
use ui::ChildLine;

use crate::brief_helper::BriefHelper;
use crate::call_program::call_program;
use crate::part_end::{RunEnd, part_list_after};
use crate::report_wait::ReportWait;
use crate::step_end::step_end;
use crate::step_lane::{Refused, StepLane};
use crate::stop_warning::warned_before_a_stop;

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
			let label = self.lane.label(step.label);
			let session = self.lane.run.session;
			let ended = self
				.told_of_a_stop(
					limit,
					supervised.as_ref(),
					session.run_bounded(label, None, program, bound),
				)
				.await;
			drop(running);
			let end = ended.as_ref().ok().map(|run| (run.stop, run.finished.end));
			self.keep_report(supervised, end).await;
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

	fn keep_report(&self, watched: Option<Supervised>, end: Option<RunEnd>) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			let Some(supervised) = watched else {
				return;
			};
			let was_cut = end.is_none_or(|(stop, _)| stop.is_some());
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
			let part_list = part_list_after(&mut report, end);
			self.part_list.borrow_mut().extend(part_list);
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

	fn stop(&self, limit: Duration) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			let session = self.lane.run.session;
			tokio::select! {
				biased;
				() = session.cancelled() => {}
				() = self.lane.stop.stopped() => {}
				() = session.clock().sleep(limit) => {}
			}
		})
	}

	fn told_of_a_stop<'step, Ended>(
		&'step self,
		limit: Duration,
		supervised: Option<&Supervised>,
		running: LocalFuture<'step, Ended>,
	) -> LocalFuture<'step, Ended>
	where
		Ended: 'step,
	{
		let halt = supervised
			.filter(|_| self.cut.is_some())
			.map(Supervised::halt);
		match halt {
			Some(known) => Box::pin(warned_before_a_stop(
				self.stop(limit),
				move || known.tell(),
				running,
			)),
			None => running,
		}
	}
}
