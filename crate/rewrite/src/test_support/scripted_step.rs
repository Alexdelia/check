use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::path::PathBuf;
use std::task::Poll;

use capture::{Call, LocalFuture, Step, StepEnd, StepRunner};

type Act<'test> = Box<dyn Fn(&Call) -> StepEnd + 'test>;

pub(crate) struct ScriptedStep<'test> {
	act: Act<'test>,
	call_list: RefCell<Vec<(String, Call)>>,
	most_running: Cell<usize>,
	running: Cell<usize>,
}

impl<'test> ScriptedStep<'test> {
	pub(crate) fn argv_list(&self) -> Vec<Vec<String>> {
		self.call_list
			.borrow()
			.iter()
			.map(|(_, call)| {
				call.argv()
					.into_iter()
					.map(|argument| argument.to_string_lossy().into_owned())
					.collect()
			})
			.collect()
	}

	pub(crate) fn call_list(&self) -> Vec<Call> {
		self.call_list
			.borrow()
			.iter()
			.map(|(_, call)| call.clone())
			.collect()
	}

	pub(crate) fn count(&self) -> usize {
		self.call_list.borrow().len()
	}

	pub(crate) fn directory_list(&self) -> Vec<PathBuf> {
		self.call_list
			.borrow()
			.iter()
			.map(|(_, call)| call.directory().to_path_buf())
			.collect()
	}

	pub(crate) fn label_list(&self) -> Vec<String> {
		self.call_list
			.borrow()
			.iter()
			.map(|(label, _)| label.clone())
			.collect()
	}

	pub(crate) const fn most_running(&self) -> usize {
		self.most_running.get()
	}

	pub(crate) fn new(act: impl Fn(&Call) -> StepEnd + 'test) -> Self {
		Self {
			act: Box::new(act),
			call_list: RefCell::default(),
			most_running: Cell::new(0),
			running: Cell::new(0),
		}
	}
}

impl StepRunner for ScriptedStep<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		Box::pin(async move {
			self.call_list
				.borrow_mut()
				.push((step.label.to_owned(), step.call.clone()));
			self.running.set(self.running.get().saturating_add(1));
			self.most_running
				.set(self.most_running.get().max(self.running.get()));
			give_way().await;
			let end = (self.act)(&step.call);
			self.running.set(self.running.get().saturating_sub(1));
			end
		})
	}
}

fn give_way() -> impl Future<Output = ()> {
	let mut has_waited = false;
	poll_fn(move |context| {
		if has_waited {
			return Poll::Ready(());
		}
		has_waited = true;
		context.waker().wake_by_ref();
		Poll::Pending
	})
}
