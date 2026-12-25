use std::fmt::{self, Debug, Formatter};
use std::pin::Pin;

use crate::{Call, Captured};

pub type LocalFuture<'run, T> = Pin<Box<dyn Future<Output = T> + 'run>>;

pub trait StepRunner {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd>;
}

pub struct Step<'step> {
	pub call: Call,
	pub label: &'step str,
	pub line: Option<&'step dyn Fn(&str)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StepEnd {
	NotStarted(String),
	Ran(Captured),
	Stopped,
	TimedOut(Captured),
}

impl Debug for Step<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Step")
			.field("call", &self.call)
			.field("label", &self.label)
			.finish_non_exhaustive()
	}
}

impl<'step> Step<'step> {
	#[must_use]
	pub const fn new(label: &'step str, call: Call) -> Self {
		Self {
			call,
			label,
			line: None,
		}
	}

	#[must_use]
	pub fn watched(self, line: &'step dyn Fn(&str)) -> Self {
		Self {
			line: Some(line),
			..self
		}
	}
}
