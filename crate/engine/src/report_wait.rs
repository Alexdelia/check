use std::io::{self, ErrorKind};
use std::time::Duration;

use capture::{LocalFuture, on_thread};
use clock::Clock;
use pipeline::StopSignal;
use trace::{Report, Supervised};

const PATIENCE: Duration = Duration::from_secs(1);
const PATIENCE_AFTER_A_CUT: Duration = Duration::from_millis(200);
const PATIENCE_WHILE_ENDING: Duration = Duration::from_secs(5);

pub(crate) struct ReportWait<'run> {
	pub clock: &'run dyn Clock,
	pub stop: &'run StopSignal,
	pub was_cut: bool,
}

impl ReportWait<'_> {
	pub(crate) async fn built<Told>(
		&self,
		building: impl Future<Output = io::Result<Told>>,
	) -> io::Result<Told> {
		tokio::select! {
			biased;
			told = building => told,
			() = self.patience_after_a_stop() => Err(ErrorKind::TimedOut.into()),
		}
	}

	async fn patience_after_a_stop(&self) {
		self.stop.stopped().await;
		self.clock.sleep(PATIENCE_WHILE_ENDING).await;
	}

	pub(crate) async fn seen<Seen>(
		&self,
		looking: impl Future<Output = io::Result<Seen>>,
		end: impl FnOnce(),
	) -> io::Result<Seen> {
		let mut waiting = Box::pin(looking);
		let patience = if self.was_cut {
			PATIENCE_AFTER_A_CUT
		} else {
			PATIENCE
		};
		tokio::select! {
			biased;
			seen = &mut waiting => return seen,
			() = self.stop.stopped(), if !self.was_cut => {}
			() = self.clock.sleep(patience) => {}
		}
		end();
		tokio::select! {
			biased;
			seen = &mut waiting => seen,
			() = self.clock.sleep(PATIENCE_WHILE_ENDING) => Err(ErrorKind::TimedOut.into()),
		}
	}
}

impl<'run> ReportWait<'run> {
	pub(crate) fn report(
		self,
		mut supervised: Supervised,
	) -> LocalFuture<'run, io::Result<Report>> {
		Box::pin(async move {
			let ending = supervised.ending();
			let looking = on_thread(move || {
				supervised.see_everything();
				supervised
			});
			let whole = self.seen(looking, || ending.begin()).await?;
			self.built(on_thread(move || whole.report())).await
		})
	}
}
