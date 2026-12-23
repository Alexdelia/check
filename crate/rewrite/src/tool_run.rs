use std::cell::{Cell, RefCell};
use std::path::Path;
use std::pin::pin;

use capture::{Call, Captured, LocalFuture, Step, StepEnd};
use futures::future::{Either, select};
use tokio::sync::{Semaphore, SemaphorePermit};
use verdict::{Breakage, JudgeEnd};

use crate::command_line::{command_text, program};
use crate::judged_file::JudgedFile;
use crate::ledger::{Ledger, breakage};
use crate::tool_failure::{tool_failure, word_text};
use crate::{FormatRequest, Rewrite};

#[derive(Debug)]
pub(crate) struct ToolRun<'run> {
	halt: Semaphore,
	ledger: RefCell<Ledger>,
	pub request: &'run FormatRequest<'run>,
	started: Cell<usize>,
}

impl<'run> ToolRun<'run> {
	pub(crate) fn break_with(&self, message: String) {
		self.end(breakage(message), String::new());
	}

	pub(crate) fn captured<'call, B>(
		&'call self,
		template: &'call [String],
		build: B,
	) -> LocalFuture<'call, Option<Captured>>
	where
		B: FnOnce() -> Call + 'call,
	{
		Box::pin(async move {
			let _permit = self.permit().await?;
			let label = self.next_label();
			self.ledger
				.borrow_mut()
				.command(command_text(template, self.request.root));
			let call = self
				.request
				.env_list
				.iter()
				.fold(build().env_clear(), |call, (name, value)| {
					call.env(name, value)
				});
			match self.request.step.run(Step::new(&label, call)).await {
				StepEnd::NotStarted(cause) => {
					self.end(not_started(program(template), &cause), String::new());
					None
				}
				StepEnd::Ran(captured) => Some(captured),
				StepEnd::Stopped => {
					self.end(JudgeEnd::Stopped, String::new());
					None
				}
				StepEnd::TimedOut(captured) => {
					self.end(JudgeEnd::TimedOut, error_words(captured));
					None
				}
			}
		})
	}

	pub(crate) fn compare(&self, file: &JudgedFile, content: Vec<u8>) {
		self.ledger.borrow_mut().compare(file, content);
	}

	fn end(&self, end: JudgeEnd, last_word: String) {
		self.ledger.borrow_mut().end(end, last_word);
		self.halt.close();
	}

	pub(crate) fn expect(&self, file_count: usize) {
		self.ledger.borrow_mut().expect(file_count);
	}

	pub(crate) fn fail(&self, template: &[String], path: &Path, words: &Captured) {
		match words.code {
			Some(code) => self
				.ledger
				.borrow_mut()
				.fail(tool_failure(path, code, words)),
			None => self.end(
				breakage(format!(
					"{program} was killed by a signal on {path}",
					path = path.display(),
					program = program(template),
				)),
				word_text(words),
			),
		}
	}

	pub(crate) fn finish(self) -> Rewrite {
		self.ledger.into_inner().finish()
	}

	pub(crate) fn new(request: &'run FormatRequest<'run>) -> Self {
		Self {
			halt: Semaphore::new(0),
			ledger: RefCell::new(Ledger::new()),
			request,
			started: Cell::new(0),
		}
	}

	fn next_label(&self) -> String {
		let number = self.started.get().saturating_add(1);
		self.started.set(number);
		let name = &self.request.check.name;
		if number == 1 {
			name.clone()
		} else {
			format!("{name}.{number}")
		}
	}

	pub(crate) fn pass(&self, path: &Path) {
		self.ledger.borrow_mut().pass(path);
	}

	fn permit(&self) -> LocalFuture<'_, Option<SemaphorePermit<'run>>> {
		Box::pin(async move {
			let halted = pin!(self.halt.acquire());
			let permit = pin!(self.request.permit.acquire());
			match select(halted, permit).await {
				Either::Left(_) => None,
				Either::Right((Ok(granted), _)) => Some(granted),
				Either::Right((Err(_), _)) => {
					self.end(JudgeEnd::Stopped, String::new());
					None
				}
			}
		})
	}

	pub(crate) fn progress(&self) {
		let progress = self.ledger.borrow().progress();
		(self.request.progress)(progress);
	}
}

fn error_words(captured: Captured) -> String {
	word_text(&Captured {
		stdout: Vec::new(),
		..captured
	})
}

fn not_started(program: &str, cause: &str) -> JudgeEnd {
	JudgeEnd::Broken(Breakage {
		help: None,
		message: format!("cannot start {program}: {cause}"),
		missing_program: Some(program.to_owned()),
	})
}
