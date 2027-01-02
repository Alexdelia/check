use std::time::Duration;

use capture::{LocalFuture, Step, StepEnd, StepRunner};
use pipeline::{StopSignal, StopSwitch};
use ui::Fragment;

use crate::check_run::CheckRun;
use crate::message::message;
use crate::step_lane::StepLane;
use crate::stopwatch::Stopwatch;

const LIMIT: Duration = Duration::from_hours(24);
const NAME: &str = "prepare";

pub(crate) struct PrepareLane<'run> {
	pub run: &'run CheckRun<'run>,
	pub told_map: &'run [(&'run str, String)],
}

impl PrepareLane<'_> {
	fn tell(&self, label: &str) {
		if !self.run.host.has_terminal {
			return;
		}
		let told = self.told_map.iter().find(|(known, _)| *known == label);
		if let Some((_, text)) = told {
			let line: Vec<Fragment> = vec![message(text)];
			self.run.session.info(None, line);
		}
	}
}

impl StepRunner for PrepareLane<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		self.tell(step.label);
		Box::pin(async move {
			let (_switch, halt): (StopSwitch, StopSignal) = StopSignal::pair();
			let stopwatch = Stopwatch::new(self.run.session.clock(), LIMIT);
			StepLane::new(NAME, self.run, &halt, &stopwatch)
				.run(step)
				.await
		})
	}
}
