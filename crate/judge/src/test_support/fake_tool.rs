use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::fmt::{self, Debug, Formatter};
use std::future::poll_fn;
use std::task::Poll;

use capture::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner};

type Answer<'run> = Box<dyn Fn(&Call) -> StepEnd + 'run>;

pub(crate) struct FakeTool<'run> {
	pub active: Cell<usize>,
	pub answer: Answer<'run>,
	pub call_list: RefCell<Vec<Call>>,
	pub label_list: RefCell<Vec<String>>,
	pub widest: Cell<usize>,
}

impl Debug for FakeTool<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("FakeTool")
			.field("call_list", &self.call_list)
			.finish_non_exhaustive()
	}
}

impl<'run> FakeTool<'run> {
	pub(crate) fn argv_list(&self) -> Vec<String> {
		self.call_list
			.borrow()
			.iter()
			.map(|call| {
				call.argv()
					.into_iter()
					.map(|word| word.to_string_lossy().into_owned())
					.collect::<Vec<_>>()
					.join(" ")
			})
			.collect()
	}

	pub(crate) fn new<F>(answer: F) -> Self
	where
		F: Fn(&Call) -> StepEnd + 'run,
	{
		Self {
			active: Cell::new(0),
			answer: Box::new(answer),
			call_list: RefCell::default(),
			label_list: RefCell::default(),
			widest: Cell::new(0),
		}
	}
}

impl StepRunner for FakeTool<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		Box::pin(async move {
			self.active.set(self.active.get().saturating_add(1));
			self.widest.set(self.widest.get().max(self.active.get()));
			self.label_list.borrow_mut().push(step.label.to_owned());
			self.call_list.borrow_mut().push(step.call.clone());
			yielded().await;
			self.active.set(self.active.get().saturating_sub(1));
			(self.answer)(&step.call)
		})
	}
}

pub(crate) fn file_list_of(call: &Call) -> Vec<String> {
	call.argv()
		.into_iter()
		.skip(1)
		.map(OsStr::to_string_lossy)
		.map(Cow::into_owned)
		.collect()
}

pub(crate) fn ran(code: i32, stdout: &str) -> StepEnd {
	StepEnd::Ran(Captured {
		code: Some(code),
		stderr: Vec::new(),
		stdout: stdout.as_bytes().to_vec(),
	})
}

pub(crate) fn ran_with_error(code: Option<i32>, stderr: &str) -> StepEnd {
	StepEnd::Ran(Captured {
		code,
		stderr: stderr.as_bytes().to_vec(),
		stdout: Vec::new(),
	})
}

async fn yielded() {
	let mut is_ready = false;
	poll_fn(|context| {
		if is_ready {
			return Poll::Ready(());
		}
		is_ready = true;
		context.waker().wake_by_ref();
		Poll::Pending
	})
	.await;
}
