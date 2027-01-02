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
	request: &'run FormatRequest<'run>,
	started: Cell<usize>,
}

impl<'run> ToolRun<'run> {
	pub(crate) fn break_as(&self, end: JudgeEnd) {
		self.end(end, String::new());
	}

	pub(crate) fn break_with(&self, message: String) {
		self.break_as(breakage(message));
	}

	pub(crate) fn captured<'call>(
		&'call self,
		template: &'call [String],
		call: Call,
		permit: SemaphorePermit<'call>,
	) -> LocalFuture<'call, Option<Captured>> {
		Box::pin(async move {
			let label = self.next_label();
			self.ledger
				.borrow_mut()
				.command(command_text(template, self.request.root));
			let scoped = self
				.request
				.env_list
				.iter()
				.fold(call.env_clear(), |scoped, (name, value)| {
					scoped.env(name, value)
				});
			let end = self.request.step.run(Step::new(&label, scoped)).await;
			drop(permit);
			match end {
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

	pub(crate) const fn new(request: &'run FormatRequest<'run>) -> Self {
		Self {
			halt: Semaphore::const_new(0),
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

	pub(crate) fn permit(&self) -> LocalFuture<'_, Option<SemaphorePermit<'run>>> {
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
		let untold_list = self.ledger.borrow_mut().untold_list();
		for end in untold_list {
			(self.request.settled)(end);
		}
	}

	pub(crate) const fn request(&self) -> &'run FormatRequest<'run> {
		self.request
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
