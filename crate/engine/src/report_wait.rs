use std::io::{self, ErrorKind};
use std::time::Duration;

use capture::{LocalFuture, on_thread};
use clock::Clock;
use trace::{Report, Supervised};

use crate::run_cut::RunCut;

const PATIENCE: Duration = Duration::from_secs(1);
const PATIENCE_AFTER_A_CUT: Duration = Duration::from_millis(200);
const PATIENCE_WHILE_ENDING: Duration = Duration::from_secs(5);

pub(crate) struct ReportWait<'run> {
	pub clock: &'run dyn Clock,
	pub cut: &'run RunCut<'run>,
	pub was_cut: bool,
}

impl<'run> ReportWait<'run> {
	pub(crate) fn report(self, supervised: Supervised) -> LocalFuture<'run, io::Result<Report>> {
		Box::pin(async move {
			let ending = supervised.ending();
			let mut waiting = Box::pin(on_thread(move || supervised.report()));
			let patience = if self.was_cut {
				PATIENCE_AFTER_A_CUT
			} else {
				PATIENCE
			};
			tokio::select! {
				biased;
				report = &mut waiting => return report,
				() = self.cut.due(), if !self.was_cut => {}
				() = self.clock.sleep(patience) => {}
			}
			ending.begin();
			tokio::select! {
				biased;
				report = &mut waiting => report,
				() = self.clock.sleep(PATIENCE_WHILE_ENDING) => Err(ErrorKind::TimedOut.into()),
			}
		})
	}
}
