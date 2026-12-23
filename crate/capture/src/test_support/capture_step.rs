use std::future::ready;
use std::io::ErrorKind;

use crate::{Capture, LocalFuture, Step, StepEnd, StepRunner};

#[derive(Debug)]
pub struct CaptureStep<'capture, C>(pub &'capture C);

impl<C> StepRunner for CaptureStep<'_, C>
where
	C: Capture,
{
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		let end = match self.0.run(&step.call) {
			Ok(captured) => {
				if let Some(line) = step.line {
					captured.text().lines().for_each(line);
				}
				StepEnd::Ran(captured)
			}
			Err(error) if error.kind() == ErrorKind::TimedOut => {
				StepEnd::TimedOut(crate::Captured::default())
			}
			Err(error) if error.kind() == ErrorKind::Interrupted => StepEnd::Stopped,
			Err(error) => StepEnd::NotStarted(error.to_string()),
		};
		Box::pin(ready(end))
	}
}
