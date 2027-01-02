use std::cell::Cell;
use std::time::Duration;

use clock::Clock;
use proc::ReportRowHandle;
use ui::ReportProgress;
use verdict::JudgeProgress;

const EVERY: Duration = Duration::from_millis(200);

pub(crate) struct ProgressView<'run> {
	clock: &'run dyn Clock,
	last: Cell<JudgeProgress>,
	row: Option<&'run ReportRowHandle<'run>>,
	told: Cell<Option<Duration>>,
}

impl<'run> ProgressView<'run> {
	pub(crate) const fn last(&self) -> JudgeProgress {
		self.last.get()
	}

	pub(crate) fn new(clock: &'run dyn Clock, row: Option<&'run ReportRowHandle<'run>>) -> Self {
		Self {
			clock,
			last: Cell::default(),
			row,
			told: Cell::new(None),
		}
	}

	pub(crate) fn tell(&self, progress: JudgeProgress) {
		self.last.set(progress);
		let now = self.clock.elapsed();
		let is_soon = self
			.told
			.get()
			.is_some_and(|told| now.saturating_sub(told) < EVERY);
		if is_soon || progress.total == 0 {
			return;
		}
		self.told.set(Some(now));
		let finished = progress.done.min(progress.total);
		let Some(row) = self.row else {
			return;
		};
		row.progress(ReportProgress {
			failed: progress.failed.min(finished),
			finished,
			..ReportProgress::new(progress.total)
		});
	}
}
