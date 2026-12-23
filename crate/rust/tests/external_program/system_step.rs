use std::cell::RefCell;
use std::future::ready;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use capture::{Capture as _, LocalFuture, Step, StepEnd, StepRunner, System};

#[derive(Debug, Default)]
pub(crate) struct SystemStep(RefCell<Vec<String>>);

impl SystemStep {
	pub(crate) fn label_list(self) -> Vec<String> {
		self.0.into_inner()
	}
}

impl StepRunner for SystemStep {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		self.0.borrow_mut().push(step.label.to_owned());
		let end = System
			.run(&step.call)
			.map_or_else(|error| StepEnd::NotStarted(error.to_string()), StepEnd::Ran);
		if let (Some(line), StepEnd::Ran(captured)) = (step.line, &end) {
			captured.error_text().lines().for_each(line);
			captured.text().lines().for_each(line);
		}
		Box::pin(ready(end))
	}
}

pub(crate) fn wait<F>(future: F) -> F::Output
where
	F: Future,
{
	let mut pinned = pin!(future);
	let mut context = Context::from_waker(Waker::noop());
	loop {
		if let Poll::Ready(output) = pinned.as_mut().poll(&mut context) {
			return output;
		}
	}
}
