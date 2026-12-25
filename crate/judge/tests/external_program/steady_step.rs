use std::cell::{Cell, RefCell};
use std::fmt::{self, Debug, Formatter};

use capture::{Capture as _, LocalFuture, Step, StepEnd, StepRunner, System, on_thread};

type Before<'step> = Box<dyn Fn(usize, &Step<'_>) -> Option<StepEnd> + 'step>;

pub(crate) struct SteadyStep<'step> {
	before: Before<'step>,
	count: Cell<usize>,
	label_list: RefCell<Vec<String>>,
}

impl Debug for SteadyStep<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("SteadyStep")
			.field("label_list", &self.label_list)
			.finish_non_exhaustive()
	}
}

impl Default for SteadyStep<'_> {
	fn default() -> Self {
		Self::with(|_, _| None)
	}
}

impl<'step> SteadyStep<'step> {
	pub(crate) fn label_list(&self) -> Vec<String> {
		self.label_list.borrow().clone()
	}

	pub(crate) fn with<F>(before: F) -> Self
	where
		F: Fn(usize, &Step<'_>) -> Option<StepEnd> + 'step,
	{
		Self {
			before: Box::new(before),
			count: Cell::new(0),
			label_list: RefCell::default(),
		}
	}
}

impl StepRunner for SteadyStep<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		Box::pin(async move {
			let count = self.count.replace(self.count.get().saturating_add(1));
			self.label_list.borrow_mut().push(step.label.to_owned());
			if let Some(end) = (self.before)(count, &step) {
				return end;
			}
			let call = step.call.clone();
			let end = on_thread(move || System.run(&call))
				.await
				.unwrap()
				.map_or_else(|error| StepEnd::NotStarted(error.to_string()), StepEnd::Ran);
			if let (Some(line), StepEnd::Ran(captured)) = (step.line, &end) {
				captured.error_text().lines().for_each(line);
				captured.text().lines().for_each(line);
			}
			end
		})
	}
}
