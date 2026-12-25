use std::cell::RefCell;
use std::future::ready;

use capture::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner};

type Answer<'answer> = Box<dyn Fn(&str, &Call) -> StepEnd + 'answer>;

pub(crate) struct AnswerStep<'answer> {
	answer: Answer<'answer>,
	call_list: RefCell<Vec<Call>>,
}

impl<'answer> AnswerStep<'answer> {
	pub(crate) fn answered(&self, label: &str, call: &Call) -> StepEnd {
		(self.answer)(label, call)
	}

	pub(crate) fn argument_list(&self) -> Vec<Vec<String>> {
		self.call_list
			.borrow()
			.iter()
			.map(|call| {
				call.argv()
					.into_iter()
					.map(|argument| argument.to_string_lossy().into_owned())
					.collect()
			})
			.collect()
	}

	pub(crate) fn env(&self, position: usize, name: &str) -> Option<String> {
		call_variable(&self.call_list.borrow()[position], name)
	}

	pub(crate) fn new(answer: impl Fn(&str, &Call) -> StepEnd + 'answer) -> Self {
		Self {
			answer: Box::new(answer),
			call_list: RefCell::default(),
		}
	}
}

impl StepRunner for AnswerStep<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		let end = (self.answer)(step.label, &step.call);
		if let (Some(line), StepEnd::Ran(captured)) = (step.line, &end) {
			captured.error_text().lines().for_each(line);
			captured.text().lines().for_each(line);
		}
		self.call_list.borrow_mut().push(step.call);
		Box::pin(ready(end))
	}
}

pub(crate) fn call_variable(call: &Call, name: &str) -> Option<String> {
	call.env_list()
		.iter()
		.find(|setting| setting.name == name)
		.and_then(|setting| setting.value.as_ref())
		.map(|value| value.to_string_lossy().into_owned())
}

pub(crate) fn ran(stdout: &str) -> StepEnd {
	ran_with(0, stdout, "")
}

pub(crate) fn ran_with(code: i32, stdout: &str, stderr: &str) -> StepEnd {
	StepEnd::Ran(Captured {
		code: Some(code),
		stderr: stderr.as_bytes().to_vec(),
		stdout: stdout.as_bytes().to_vec(),
	})
}
